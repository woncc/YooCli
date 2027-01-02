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
