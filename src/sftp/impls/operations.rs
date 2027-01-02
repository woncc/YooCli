use super::*;

fn checked(path: &str) -> Result<&str> {
    let path = path.trim_end_matches('/');
    anyhow::ensure!(
        path.starts_with('/')
            && !path.contains('\0')
            && path[1..].split('/').all(|s| !matches!(s, "" | "." | "..")),
        "Invalid remote path"
    );
    Ok(path)
}

fn removal(paths: &[String]) -> Result<String> {
    anyhow::ensure!(!paths.is_empty(), "Empty selection");
    let mut cmd = String::from("exec rm -rf --");
    for path in paths {
        cmd.push(' ');
        cmd.push_str(&sh_quote(checked(path)?));
    }
    Ok(cmd)
}

// A refused exec may fall back to SFTP. An error after the command started
// must reach the caller, especially on partial success or a lost connection.
async fn native(
    link: &SftpLink,
    cmd: &str,
    stop: &mut tokio::sync::watch::Receiver<u64>,
) -> Result<bool> {
    let Some((command, input)) = link.elevation.file_command(cmd) else {
        return Ok(false);
    };
    let Ok(mut ch) = link.handle.channel_open_session().await else {
        return Ok(false);
    };
    anyhow::ensure!(!stop.has_changed().unwrap_or(true), "Cancelled");
    ch.exec(true, command.as_bytes()).await?;
    if let Some(input) = input {
        ch.data(input.as_bytes()).await?;
    }
    let _ = ch.eof().await;
    let mut status = None;
    let mut output = Vec::new();
    loop {
        let msg = tokio::select! {
            biased;
            _=stop.changed()=>{
                let _=ch.signal(russh::Sig::TERM).await;
                let _=ch.close().await;
                anyhow::bail!("{}",t("已终止","Cancelled"));
            }
            msg=ch.wait()=>msg,
        };
        match msg {
            Some(russh::ChannelMsg::Failure) => return Ok(false),
            Some(russh::ChannelMsg::ExitStatus { exit_status }) => status = Some(exit_status),
            Some(
                russh::ChannelMsg::ExtendedData { data, .. } | russh::ChannelMsg::Data { data },
            ) => {
                output.extend_from_slice(&data[..data.len().min(4096 - output.len())]);
            }
            Some(russh::ChannelMsg::Close) | None => break,
            _ => {}
        }
    }
    let error = String::from_utf8_lossy(&output);
    if error.contains("allows sftp connections only") || status == Some(127) {
        return Ok(false);
    }
    anyhow::ensure!(
        status == Some(0),
        "Remote operation {:?}: {}",
        status,
        error.trim()
    );
    Ok(true)
}

pub(super) async fn delete(
    link: &SftpLink,
    sftp: &SftpSession,
    paths: &[String],
    mut stop: tokio::sync::watch::Receiver<u64>,
) -> Result<()> {
    let cmd = removal(paths)?;
    if cmd.len() < 100_000 && native(link, &cmd, &mut stop).await? {
        return Ok(());
    }
    tokio::select! {
        biased;
        _=stop.changed()=>anyhow::bail!("{}",t("已终止","Cancelled")),
        res=async {
            for path in paths {
                let path=checked(path)?;
                let meta=sftp.symlink_metadata(path).await?;
                if meta.is_dir() { remove_dir_recursive(sftp,path).await?; }
                else { sftp.remove_file(path).await?; }
            }
            Ok(())
        }=>res
    }
}

#[test]
fn batch_delete_quotes_literal_names_and_rejects_root() {
    for path in [
        "", "/", "///", "/tmp/..", "/./", "relative", "/a/../b", "/a//b",
    ] {
        assert!(removal(&[path.to_owned()]).is_err());
    }
    let items = (0..10000)
        .map(|i| format!("/tmp/demo/a'{i}"))
        .collect::<Vec<_>>();
    let command = removal(&items).unwrap();
    assert!(command.starts_with("exec rm -rf -- '/tmp/demo/a'\\''0'"));
    assert!(command.ends_with("9999'"));
}

type Stop = tokio::sync::watch::Receiver<u64>;

async fn destination(fs: &SftpSession, dir: &str, name: &str) -> Result<String> {
    let dir = dir.trim_end_matches('/');
    for i in 0..1000 {
        let candidate = if i == 0 {
            name.to_owned()
        } else {
            numbered_name(name, i)
        };
        let path = format!("{dir}/{candidate}");
        checked(&path)?;
        match fs.symlink_metadata(&path).await {
            Ok(_) => continue,
            Err(SftpError::Status(s)) if s.status_code == StatusCode::NoSuchFile => {
                return Ok(path)
            }
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("Too many name conflicts")
}

async fn same_server(
    link: &SftpLink,
    fs: &SftpSession,
    paths: &[String],
    dir: &str,
    cut: bool,
    mut stop: Stop,
) -> Result<()> {
    for path in paths {
        let path = checked(path)?;
        if cut && parent_dir(path) == dir {
            continue;
        }
        let dest = destination(fs, dir, path.rsplit('/').next().unwrap_or(path)).await?;
        anyhow::ensure!(
            !dest.starts_with(&format!("{path}/")),
            "Cannot paste inside the source"
        );
        anyhow::ensure!(!stop.has_changed().unwrap_or(true), "Cancelled");
        if cut {
            tokio::select! {
                biased;
                _=stop.changed()=>anyhow::bail!("Cancelled"),
                result=fs.rename(path,&dest)=>result?,
            }
        } else {
            let cmd = format!("exec cp -a -n -- {} {}", sh_quote(path), sh_quote(&dest));
            anyhow::ensure!(
                native(link, &cmd, &mut stop).await?,
                "Server does not support native copy"
            );
            fs.symlink_metadata(&dest)
                .await
                .context("Verify remote copy")?;
        }
    }
    Ok(())
}

struct Entry {
    source: String,
    target: String,
    directory: bool,
    size: u64,
    modified: Option<u32>,
}

type Progress<'a> = Option<(
    &'a UnboundedSender<SftpCommand>,
    &'a UnboundedSender<SftpCommand>,
)>;

struct RelayProgress<'a> {
    queues: Progress<'a>,
    total: u64,
    // All files in the batch report acknowledged bytes to the same counters.
    state: Mutex<(u64, Option<Instant>)>,
}

impl RelayProgress<'_> {
    fn acknowledge(&self, bytes: u64) {
        let Some((source, target)) = self.queues else {
            return;
        };
        let mut state = self.state.lock().unwrap();
        state.0 += bytes;
        if state.0 == self.total
            || state
                .1
                .is_none_or(|last| last.elapsed() >= Duration::from_millis(150))
        {
            state.1 = Some(Instant::now());
            let label = format!(
                "{} {} / {}",
                t("跨服传输", "Transferring"),
                format_size(state.0),
                format_size(self.total)
            );
            for queue in [source, target] {
                let _ = queue.send(SftpCommand::RelayProgress(label.clone()));
            }
        }
    }
}

async fn relay_channel(link: &SftpLink) -> Result<RawSftpSession> {
    let stream = link.elevation.open_stream(&link.handle).await?;
    let raw = RawSftpSession::new(stream);
    raw.init().await.context("SFTP relay handshake")?;
    Ok(raw)
}

// The ordered read buffer feeds the bounded, unordered write set directly.
// A full write set stops polling the read stream, without a third staging queue.
async fn stream_blocks(
    src: &RawSftpSession,
    input: &str,
    reads: usize,
    dst: &RawSftpSession,
    output: &str,
    writes: usize,
    size: u64,
    progress: &RelayProgress<'_>,
) -> Result<()> {
    use futures::TryStreamExt;
    let chunk = upload_chunk_size(writes);
    futures::stream::iter((0..size).step_by(chunk))
        .map(|offset| async move {
            let len = (size - offset).min(chunk as u64) as usize;
            let data = read_download_block(src, input, offset, len).await?;
            Ok::<_, anyhow::Error>((offset, data))
        })
        .buffered(reads)
        .try_for_each_concurrent(writes, |(offset, data)| async move {
            let count = data.len() as u64;
            dst.write(output, offset, data)
                .await
                .context("write relay destination")?;
            progress.acknowledge(count);
            Ok(())
        })
        .await
}

async fn relay_file(
    src: &SftpLink,
    dst: &SftpLink,
    entry: &Entry,
    progress: &RelayProgress<'_>,
) -> Result<()> {
    // Both directions must take the same pair of permits in the same order.
    let (mut first, mut second) = (&src.transfer_slots, &dst.transfer_slots);
    if Arc::as_ptr(first) > Arc::as_ptr(second) {
        std::mem::swap(&mut first, &mut second);
    }
    let _first = first.acquire().await?;
    let _second = second.acquire().await?;
    let (reader, writer) = tokio::try_join!(relay_channel(src), relay_channel(dst))?;
    let input = reader
        .open(&entry.source, OpenFlags::READ, FileAttributes::default())
        .await?
        .handle;
    let output = writer
        .open(
            &entry.target,
            OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE,
            FileAttributes::default(),
        )
        .await?
        .handle;
    let result = stream_blocks(
        &reader,
        &input,
        src.pipeline,
        &writer,
        &output,
        dst.pipeline,
        entry.size,
        progress,
    )
    .await;
    let (read_close, write_close) = tokio::join!(reader.close(input), writer.close(output));
    result?;
    read_close?;
    write_close?;
    Ok(())
}

async fn relay(
    src: &SftpSession,
    dst: &SftpSession,
    links: (&SftpLink, &SftpLink),
    paths: &[String],
    dir: &str,
    cut: bool,
    mut stop: Stop,
    mut target_stop: Stop,
    progress: Progress<'_>,
) -> Result<()> {
    use futures::TryStreamExt;
    let mut entries = Vec::<Entry>::new();
    let transfer = async {
        let mut todo = std::collections::VecDeque::new();
        for path in paths {
            let path = checked(path)?;
            let target = destination(dst, dir, path.rsplit('/').next().unwrap_or(path)).await?;
            todo.push_back((path.to_owned(), target));
        }
        // Keep parents before children for creation and reverse-order removal.
        while !todo.is_empty() {
            let batch: Vec<_> = todo
                .drain(..todo.len().min(MAX_PARALLEL_TRANSFERS))
                .collect();
            let mut stats = futures::stream::iter(batch)
                .map(|(source, target)| async move {
                    let meta = src.symlink_metadata(&source).await?;
                    Ok::<_, anyhow::Error>((source, target, meta))
                })
                .buffered(MAX_PARALLEL_TRANSFERS);
            while let Some((source, target, meta)) = stats.try_next().await? {
                if meta.is_dir() {
                    for child in src.read_dir(&source).await? {
                        let name = child.file_name();
                        if name == "." || name == ".." {
                            continue;
                        }
                        anyhow::ensure!(
                            !name.is_empty()
                                && !name.contains('/')
                                && !name.contains('\0')
                                && !name.contains('\u{fffd}'),
                            "Invalid remote name"
                        );
                        todo.push_back((format!("{source}/{name}"), format!("{target}/{name}")));
                    }
                } else {
                    anyhow::ensure!(
                        meta.is_regular() && meta.size.is_some(),
                        "Unsupported file type: {source}"
                    );
                }
                entries.push(Entry {
                    source,
                    target,
                    directory: meta.is_dir(),
                    size: meta.size.unwrap_or(0),
                    modified: meta.mtime,
                });
            }
        }
        for item in entries.iter().filter(|e| e.directory) {
            dst.create_dir(&item.target).await?;
        }
        let total = entries
            .iter()
            .filter(|e| !e.directory)
            .try_fold(0u64, |sum, e| sum.checked_add(e.size))
            .context("Relay batch size overflow")?;
        let meter = RelayProgress {
            queues: progress,
            total,
            state: Mutex::new((0, None)),
        };
        futures::stream::iter(
            entries
                .iter()
                .filter(|e| !e.directory)
                .map(Ok::<_, anyhow::Error>),
        )
        .try_for_each_concurrent(MAX_PARALLEL_TRANSFERS, |item| {
            relay_file(links.0, links.1, item, &meter)
        })
        .await?;

        // Check the entire destination and, for moves, the original snapshot
        // before allowing the first source removal.
        futures::stream::iter(entries.iter().map(Ok::<_, anyhow::Error>))
            .try_for_each_concurrent(MAX_PARALLEL_TRANSFERS, |item| async move {
                let remote = dst.symlink_metadata(&item.target).await?;
                anyhow::ensure!(
                    if item.directory {
                        remote.is_dir()
                    } else {
                        remote.is_regular() && remote.size == Some(item.size)
                    },
                    "Incomplete upload: {}",
                    item.target
                );
                if cut {
                    let meta = src.symlink_metadata(&item.source).await?;
                    anyhow::ensure!(
                        meta.mtime == item.modified
                            && if item.directory {
                                meta.is_dir()
                            } else {
                                meta.is_regular() && meta.size == Some(item.size)
                            },
                        "Source changed: {}",
                        item.source
                    );
                }
                Ok(())
            })
            .await
    };
    tokio::select! {
        biased;
        _=stop.changed()=>anyhow::bail!("Cancelled"),
        _=target_stop.changed()=>anyhow::bail!("Cancelled"),
        result=transfer=>result?,
    }
    if cut {
        for item in entries.iter().rev() {
            anyhow::ensure!(
                !stop.has_changed().unwrap_or(true) && !target_stop.has_changed().unwrap_or(true),
                "Cancelled"
            );
            if item.directory {
                src.remove_dir(&item.source).await?;
            } else {
                src.remove_file(&item.source).await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod relay_tests {
    use super::*;
    use russh_sftp::protocol::{Data, Status};

    #[derive(Clone)]
    struct Fixture {
        src: Arc<Vec<u8>>,
        dst: Arc<Mutex<Vec<u8>>>,
        first_write: Arc<AtomicBool>,
        reject_write: bool,
    }

    impl russh_sftp::server::Handler for Fixture {
        type Error = StatusCode;

        fn unimplemented(&self) -> StatusCode {
            StatusCode::OpUnsupported
        }

        async fn read(
            &mut self,
            id: u32,
            _: String,
            offset: u64,
            len: u32,
        ) -> Result<Data, StatusCode> {
            // Do not serve the final block until the first write arrives.
            // A batch download before upload cannot complete this exchange.
            if offset >= 512 * 1024 {
                while !self.first_write.load(Ordering::Acquire) {
                    tokio::task::yield_now().await;
                }
            }
            let start = offset as usize;
            let end = start + len.min(6001) as usize;
            Ok(Data {
                id,
                data: self.src[start..end].to_vec(),
            })
        }
        async fn write(
            &mut self,
            id: u32,
            _: String,
            offset: u64,
            data: Vec<u8>,
        ) -> Result<Status, StatusCode> {
            if self.reject_write {
                return Err(StatusCode::Failure);
            }
            let offset = offset as usize;
            self.dst.lock().unwrap()[offset..offset + data.len()].copy_from_slice(&data);
            self.first_write.store(true, Ordering::Release);
            Ok(Status {
                id,
                status_code: StatusCode::Ok,
                error_message: String::new(),
                language_tag: String::new(),
            })
        }
    }

    async fn raw(fixture: Fixture) -> Result<RawSftpSession> {
        let (client, server) = tokio::io::duplex(256 * 1024);
        russh_sftp::server::run(server, fixture).await;
        let raw = RawSftpSession::new(client);
        raw.init().await?;
        Ok(raw)
    }

    #[tokio::test]
    async fn relay_overlaps_short_reads_and_writes_and_propagates_errors() -> Result<()> {
        for (len, writes, fail) in [
            (0, 32, false),
            (700_011, 32, false),
            (700_011, 128, false),
            (70_000, 32, true),
        ] {
            let fixture = Fixture {
                src: Arc::new((0..len).map(|i| (i % 251) as u8).collect()),
                dst: Arc::new(Mutex::new(vec![0; len])),
                first_write: Arc::new(AtomicBool::new(false)),
                reject_write: fail,
            };
            let reader = raw(fixture.clone()).await?;
            let writer = raw(fixture.clone()).await?;
            let meter = RelayProgress {
                queues: None,
                total: len as u64,
                state: Mutex::new((0, None)),
            };
            let result = tokio::time::timeout(
                Duration::from_secs(5),
                stream_blocks(&reader, "in", 4, &writer, "out", writes, len as u64, &meter),
            )
            .await?;
            if fail {
                assert!(result.is_err());
            } else {
                result?;
                assert!(fixture.src.as_slice() == fixture.dst.lock().unwrap().as_slice());
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn paste(
    link: &SftpLink,
    src: &SftpSession,
    paths: &[String],
    dir: &str,
    cut: bool,
    same: bool,
    source: &UnboundedSender<SftpCommand>,
    target: &UnboundedSender<SftpCommand>,
    mut stop: Stop,
    mut target_stop: Stop,
) -> Result<()> {
    if dir != "/" {
        checked(dir)?;
    }
    anyhow::ensure!(!paths.is_empty(), "Empty selection");
    if same && stop.same_channel(&target_stop) {
        return same_server(link, src, paths, dir, cut, stop).await;
    }
    let (session, rx) = tokio::sync::oneshot::channel();
    let (_done, finished) = tokio::sync::oneshot::channel();
    target
        .send(SftpCommand::Relay { session, finished })
        .map_err(|_| anyhow!("Target disconnected"))?;
    let dst = tokio::select! {
        biased;
        _=stop.changed()=>anyhow::bail!("Cancelled"),
        _=target_stop.changed()=>anyhow::bail!("Cancelled"),
        result=rx=>result?,
    };
    if same {
        // Forward either tab's cancellation to the active exec channel.
        let (signal, rx) = tokio::sync::watch::channel(0);
        let op = same_server(link, src, paths, dir, cut, rx);
        tokio::pin!(op);
        tokio::select! {
            biased;
            _=stop.changed()=>{},
            _=target_stop.changed()=>{},
            result=&mut op=>return result,
        }
        signal.send_replace(1);
        op.await
    } else {
        relay(
            src,
            &dst.session,
            (link, &dst.link),
            paths,
            dir,
            cut,
            stop,
            target_stop,
            Some((source, target)),
        )
        .await
    }
}

// Run separately with two disposable, pinned loopback SFTP roots. The second
// endpoint refuses exec, simulating an SFTP-only account.
#[tokio::test]
#[ignore = "requires isolated loopback SFTP fixtures"]
async fn isolated_file_operations() -> Result<()> {
    let dir = std::env::var("YOOCLI_TEST_SFTP_PROFILE")?;
    crate::config::configure_profile(&mut vec!["--data-dir".into(), dir])?;
    let mut session = Session::new_empty();
    session.host = "127.0.0.1".into();
    session.user = "fixture".into();
    session.password = crate::config::Secret::new("fixture");
    let (events, _rx) = mpsc::unbounded_channel();
    session.port = std::env::var("YOOCLI_TEST_SFTP_PORT")?.parse()?;
    let (link, src) = open_sftp_link(&session, &[], &events).await?;
    session.port = std::env::var("YOOCLI_TEST_SFTP_SECOND")?.parse()?;
    let (restricted, dst) = open_sftp_link(&session, &[], &events).await?;
    let (tx, stop) = tokio::sync::watch::channel(0);
    let (other, stop2) = tokio::sync::watch::channel(0);
    let path = format!("/yc-{}", Uuid::new_v4());
    for fs in [&src, &dst] {
        fs.create_dir(&path).await?;
    }
    let file = format!("{path}/test '文");
    let folder = format!("{path}/sub");
    src.create_dir(&folder).await?;
    use tokio::io::AsyncWriteExt;
    let mut initial = src.create(&file).await.context("create fixture")?;
    initial.write_all(b"original").await?;
    initial.shutdown().await?;
    let files = vec![file.clone()];
    same_server(&link, &src, &files, &folder, false, stop.clone()).await?;
    let copy = format!("{folder}/test '文");
    assert_eq!(src.read(&copy).await?, b"original");
    same_server(&link, &src, &[copy.clone()], &path, true, stop.clone()).await?;
    assert!(src.metadata(&copy).await.is_err());
    assert_eq!(src.read(format!("{path}/test '文 (1)")).await?, b"original");
    let mut existing = dst.create(&file).await?;
    existing.write_all(b"keep").await?;
    existing.shutdown().await?;
    let (local, mut left) = mpsc::unbounded_channel();
    let (remote, mut right) = mpsc::unbounded_channel();
    relay(
        &src,
        &dst,
        (&link, &restricted),
        &files,
        &path,
        false,
        stop.clone(),
        stop2.clone(),
        Some((&local, &remote)),
    )
    .await?;
    assert_eq!(src.read(&file).await?, b"original");
    assert_eq!(dst.read(&file).await?, b"keep");
    assert_eq!(dst.read(format!("{path}/test '文 (1)")).await?, b"original");
    assert!(matches!((left.try_recv(), right.try_recv()),
        (Ok(SftpCommand::RelayProgress(a)), Ok(SftpCommand::RelayProgress(b))) if a == b && !a.is_empty()));
    dst.remove_file(&file).await?;
    assert!(relay(
        &src,
        &dst,
        (&link, &restricted),
        &files,
        "/missing",
        true,
        stop.clone(),
        stop2.clone(),
        None
    )
    .await
    .is_err());
    assert_eq!(src.read(&file).await?, b"original");
    let cancelled = relay(
        &src,
        &dst,
        (&link, &restricted),
        &files,
        &path,
        true,
        stop.clone(),
        stop2.clone(),
        None,
    );
    tokio::pin!(cancelled);
    tokio::select! {
        biased;
        _=&mut cancelled=>panic!("transfer finished before the first server response"),
        _=tokio::task::yield_now()=>{other.send_replace(1);}
    }
    assert!(cancelled.await.is_err());
    assert_eq!(src.read(&file).await?, b"original");
    relay(
        &src,
        &dst,
        (&link, &restricted),
        &files,
        &path,
        true,
        stop.clone(),
        other.subscribe(),
        None,
    )
    .await?;
    assert!(src.metadata(&file).await.is_err());
    assert_eq!(dst.read(&file).await?, b"original");
    delete(&restricted, &dst, &[path.clone()], stop.clone()).await?;
    assert!(dst.metadata(&path).await.is_err());
    let start = Instant::now();
    delete(&link, &src, &[path.clone()], stop).await?;
    eprintln!("remote removal {:?}", start.elapsed());
    assert!(src.metadata(&path).await.is_err());
    drop(tx);
    Ok(())
}

#[tokio::test]
async fn clipboard_routes_by_server_identity_and_preserves_cut() {
    fn fixture(host: &str, port: u16, user: &str) -> (SftpHandle, UnboundedReceiver<SftpCommand>) {
        let (commands, rx) = mpsc::unbounded_channel();
        (
            SftpHandle {
                endpoint: vec![(
                    host.into(),
                    port,
                    user.into(),
                    String::new(),
                    String::new(),
                    String::new(),
                )],
                stop: tokio::sync::watch::channel(0).0,
                commands,
                join: tokio::spawn(async {}),
            },
            rx,
        )
    }
    let (src, mut queue) = fixture("host", 22, "user");
    let (alias, _) = fixture("host", 22, "user");
    assert!(src.same_server(&src) && src.same_server(&alias));
    for peer in [
        fixture("other", 22, "user").0,
        fixture("host", 2222, "user").0,
        fixture("host", 22, "other").0,
    ] {
        assert!(!src.same_server(&peer));
        for cut in [false, true] {
            assert!(src.paste(&peer, vec!["/a".into()], "/b".into(), cut));
            assert!(
                matches!(queue.try_recv(),Ok(SftpCommand::Paste{same:false,cut:editing,..}) if editing==cut)
            );
        }
    }
}

/// Requires two isolated CONNECT listeners routing otherwise unresolvable
/// fixture names to a pinned loopback SSH server, plus its direct port.
#[tokio::test]
#[ignore = "requires isolated direct and proxied SFTP fixtures"]
async fn isolated_proxy_routes_and_throughput() -> Result<()> {
    crate::config::configure_profile(&mut vec![
        "--data-dir".into(),
        std::env::var("YOOCLI_TEST_SFTP_PROFILE")?,
    ])?;
    let mut session = Session::new_empty();
    session.host = "127.0.0.1".into();
    session.user = "fixture".into();
    session.password = crate::config::Secret::new("fixture");
    session.port = std::env::var("YOOCLI_TEST_SFTP_PORT")?.parse()?;
    let (events, _rx) = mpsc::unbounded_channel();
    let mut a = session.clone();
    let mut b = session.clone();
    a.host = "a.invalid".into();
    b.host = "b.invalid".into();
    a.proxy = std::env::var("YOOCLI_TEST_PROXY_A")?;
    b.proxy = std::env::var("YOOCLI_TEST_PROXY_B")?;
    let (one, two) = tokio::join!(
        crate::ssh::check_proxy_channels(a.clone(), events.clone()),
        crate::ssh::check_proxy_channels(b.clone(), events.clone())
    );
    one?;
    two?;
    let temp = tempfile::tempdir()?;
    let input = temp.path().join("input");
    let output = temp.path().join("output");
    let bytes = vec![0x55; 16 * 1024 * 1024];
    std::fs::write(&input, &bytes)?;
    for route in [session, a, b] {
        let (link, fs) = open_sftp_link(&route, &[], &events).await?;
        link.handle.send_ping().await?;
        let remote = format!("/yc-{}", Uuid::new_v4());
        let cancel = Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        assert!(
            upload_pipelined(&link, &input, &remote, "input", "up", &events, &cancel, false)
                .await?
        );
        let up = start.elapsed();
        let start = Instant::now();
        assert!(
            download_impl(
                &link,
                &remote,
                output.to_str().unwrap(),
                "output",
                "down",
                &events,
                &cancel,
                false,
                false
            )
            .await?
        );
        eprintln!(
            "{} up {:.2} down {:.2} MiB/s",
            route.host,
            16.0 / up.as_secs_f64(),
            16.0 / start.elapsed().as_secs_f64()
        );
        assert!(std::fs::read(&output)? == bytes);
        std::fs::remove_file(&output)?;
        fs.remove_file(&remote).await?;
    }
    Ok(())
}

/// Same pinned roots as isolated_file_operations, with one delayed CONNECT
/// listener per root. Seed and verify over direct links outside the timing.
#[tokio::test]
#[ignore = "requires isolated two-server relay fixtures"]
async fn isolated_relay_throughput() -> Result<()> {
    use tokio::io::AsyncWriteExt;
    crate::config::configure_profile(&mut vec![
        "--data-dir".into(),
        std::env::var("YOOCLI_TEST_SFTP_PROFILE")?,
    ])?;
    let (events, _rx) = mpsc::unbounded_channel();
    let mut a = Session::new_empty();
    a.host = "127.0.0.1".into();
    a.user = "fixture".into();
    a.password = crate::config::Secret::new("fixture");
    a.port = std::env::var("YOOCLI_TEST_SFTP_PORT")?.parse()?;
    let mut b = a.clone();
    b.port = std::env::var("YOOCLI_TEST_SFTP_SECOND")?.parse()?;
    let (_one, seed) = open_sftp_link(&a, &[], &events).await?;
    let (_two, check) = open_sftp_link(&b, &[], &events).await?;
    a.host = "a.invalid".into();
    b.host = "b.invalid".into();
    a.proxy = std::env::var("YOOCLI_TEST_PROXY_A")?;
    b.proxy = std::env::var("YOOCLI_TEST_PROXY_B")?;
    let (left, src) = open_sftp_link(&a, &[], &events).await?;
    let (right, dst) = open_sftp_link(&b, &[], &events).await?;
    let (_stop, s) = tokio::sync::watch::channel(0);
    let (_cancel, c) = tokio::sync::watch::channel(0);
    for (count, len) in [(1, 8 * 1024 * 1024 + 113), (16, 4097)] {
        let root = format!("/yc-{}", Uuid::new_v4());
        seed.create_dir(&root).await?;
        let payload: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        for i in 0..count {
            let mut file = seed.create(format!("{root}/{i}")).await?;
            file.write_all(&payload).await?;
            file.shutdown().await?;
        }
        seed.create_dir(format!("{root}/empty")).await?;
        seed.create(format!("{root}/zero"))
            .await?
            .shutdown()
            .await?;
        let start = Instant::now();
        relay(
            &src,
            &dst,
            (&left, &right),
            &[root.clone()],
            "/",
            true,
            s.clone(),
            c.clone(),
            None,
        )
        .await?;
        eprintln!("relay {count} x {len}: {:?}", start.elapsed());
        assert!(seed.metadata(&root).await.is_err());
        assert!(check.metadata(format!("{root}/empty")).await?.is_dir());
        assert_eq!(check.metadata(format!("{root}/zero")).await?.size, Some(0));
        for i in 0..count {
            assert!(check.read(format!("{root}/{i}")).await? == payload);
        }
        remove_dir_recursive(&check, &root).await?;
    }
    // Change a source or interrupt from either side after a real write has
    // been acknowledged. No file in the move may be deleted in these cases.
    for mode in [
        "source changed",
        "target changed",
        "cancel source",
        "cancel target",
    ] {
        let root = format!("/yc-{}", Uuid::new_v4());
        seed.create_dir(&root).await?;
        let one = format!("{root}/a");
        let two = format!("{root}/b");
        for name in [&one, &two] {
            let mut f = seed.create(name).await?;
            f.write_all(&[42; 8193]).await?;
            f.shutdown().await?;
        }
        let (notify, mut rx) = mpsc::unbounded_channel();
        let (peer, _) = mpsc::unbounded_channel();
        let (cancel_src, sc) = tokio::sync::watch::channel(0);
        let (cancel_dst, dc) = tokio::sync::watch::channel(0);
        let batch = [root.clone()];
        let result = relay(
            &src,
            &dst,
            (&left, &right),
            &batch,
            "/",
            true,
            sc,
            dc,
            Some((&notify, &peer)),
        );
        tokio::pin!(result);
        tokio::select! {
            early=&mut result=>panic!("no transfer progress: {early:?}"),
            Some(SftpCommand::RelayProgress(_))=rx.recv()=>{}
        }
        match mode {
            "source changed" => seed.create(&one).await?.shutdown().await?,
            "target changed" => check.create(&one).await?.shutdown().await?,
            "cancel source" => {
                cancel_src.send_replace(1);
            }
            _ => {
                cancel_dst.send_replace(1);
            }
        }
        assert!(result.await.is_err(), "{mode}");
        assert!(seed.metadata(&one).await?.is_regular());
        assert_eq!(seed.metadata(&two).await?.size, Some(8193));
    }

    Ok(())
}
