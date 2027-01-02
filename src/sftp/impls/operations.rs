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
    local: Option<PathBuf>,
    size: u64,
    modified: Option<u32>,
}

// Use opaque local names, never interpret a remote filename as a Windows path.
type Progress<'a> = Option<(
    &'a UnboundedSender<SftpCommand>,
    &'a UnboundedSender<SftpCommand>,
)>;

async fn relay_copy(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    size: u64,
    phase: &str,
    progress: Progress<'_>,
    last: &mut Option<Instant>,
) -> Result<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf = vec![0; 128 * 1024];
    let mut copied = 0;
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            return Ok(copied);
        }
        writer.write_all(&buf[..n]).await?;
        copied += n as u64;
        if let Some((source, target)) = progress {
            if last.is_none_or(|when| when.elapsed().as_millis() >= 150) {
                *last = Some(Instant::now());
                let label = format!("{phase} {} / {}", format_size(copied), format_size(size));
                for queue in [source, target] {
                    let _ = queue.send(SftpCommand::RelayProgress(label.clone()));
                }
            }
        }
    }
}

async fn relay(
    src: &SftpSession,
    dst: &SftpSession,
    paths: &[String],
    dir: &str,
    cut: bool,
    mut stop: Stop,
    mut target_stop: Stop,
    progress: Progress<'_>,
) -> Result<()> {
    use tokio::io::AsyncWriteExt;
    let tmp = tempfile::Builder::new()
        .prefix("yoocli-transfer-")
        .tempdir()?;
    let mut entries = Vec::<Entry>::new();
    let mut last = None;
    let transfer = async {
        for path in paths {
            let path = checked(path)?;
            let target = destination(dst, dir, path.rsplit('/').next().unwrap_or(path)).await?;
            let mut todo = vec![(path.to_owned(), target)];
            while let Some((source, target)) = todo.pop() {
                let meta = src.symlink_metadata(&source).await?;
                let size = meta.size.unwrap_or(0);
                let local = if meta.is_dir() {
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
                        todo.push((format!("{source}/{name}"), format!("{target}/{name}")));
                    }
                    None
                } else {
                    anyhow::ensure!(
                        meta.is_regular() && meta.size.is_some(),
                        "Unsupported file type: {source}"
                    );
                    let file = tmp.path().join(entries.len().to_string());
                    let mut input = src.open(&source).await?;
                    let mut out = tokio::fs::File::create(&file).await?;
                    let copied = relay_copy(
                        &mut input,
                        &mut out,
                        size,
                        t("跨服下载", "Relay download"),
                        progress,
                        &mut last,
                    )
                    .await?;
                    out.flush().await?;
                    anyhow::ensure!(copied == size, "Incomplete download: {source}");
                    Some(file)
                };
                entries.push(Entry {
                    source,
                    target,
                    local,
                    size,
                    modified: meta.mtime,
                });
            }
        }
        last = None;
        for item in &entries {
            if let Some(file) = &item.local {
                let mut input = tokio::fs::File::open(file).await?;
                let mut out = dst
                    .open_with_flags(
                        &item.target,
                        OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE,
                    )
                    .await?;
                let copied = relay_copy(
                    &mut input,
                    &mut out,
                    item.size,
                    t("跨服上传", "Relay upload"),
                    progress,
                    &mut last,
                )
                .await?;
                out.shutdown().await?;
                anyhow::ensure!(
                    copied == item.size
                        && dst.metadata(&item.target).await?.size == Some(item.size),
                    "Incomplete upload: {}",
                    item.target
                );
            } else {
                dst.create_dir(&item.target).await?;
            }
        }
        if cut {
            for item in &entries {
                let meta = src.symlink_metadata(&item.source).await?;
                anyhow::ensure!(
                    meta.mtime == item.modified
                        && if item.local.is_some() {
                            meta.is_regular() && meta.size == Some(item.size)
                        } else {
                            meta.is_dir()
                        },
                    "Source changed: {}",
                    item.source
                );
            }
        }
        Ok::<(), anyhow::Error>(())
    };
    tokio::select! {
        biased;
        _=stop.changed()=>anyhow::bail!("Cancelled"),
        _=target_stop.changed()=>anyhow::bail!("Cancelled"),
        result=transfer=>result?,
    }
    tmp.close()?;
    // Only commit after the complete batch has been verified. Never recursively
    // remove a source directory: new files added during transfer must survive.
    if cut {
        anyhow::ensure!(
            !stop.has_changed().unwrap_or(true) && !target_stop.has_changed().unwrap_or(true),
            "Cancelled"
        );
        for item in entries.iter().rev() {
            if item.local.is_some() {
                src.remove_file(&item.source).await?;
            } else {
                src.remove_dir(&item.source).await?;
            }
        }
    }
    Ok(())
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
            &dst.0,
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
    assert!(relay(
        &src,
        &dst,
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
                endpoint: vec![(host.into(), port, user.into(), String::new(), String::new(), String::new())],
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
