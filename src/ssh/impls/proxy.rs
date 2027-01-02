//! Outbound proxy support for SSH / SFTP connections (issue #7).
//!
//! Establishes the TCP stream to the target host **through a proxy**, then the
//! caller hands that stream to `russh::client::connect_stream`.  Both proxy
//! kinds end up as a transparent `TcpStream`:
//!
//! * **SOCKS5** (`socks5://` / `socks5h://`) via `tokio-socks`; after the
//!   handshake we unwrap to the inner `TcpStream`.
//! * **HTTP CONNECT** (`http://`): we issue an HTTP
//!   `CONNECT host:port` and reuse the same socket as the tunnel.
//!
//! The proxy is taken from the per-session setting, falling back to the standard
//! `ALL_PROXY` / `all_proxy` environment variable.

use anyhow::{anyhow, bail, Context, Result};
use base64::Engine as _;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::structs::{ProxyConfig, ProxyKind};
use crate::config::Secret;

/// Resolve the proxy for a session: the explicit `session_proxy` string if set,
/// otherwise the `ALL_PROXY` / `all_proxy` environment variable.  Returns `None`
/// for a direct connection.
pub fn resolve(session_proxy: &str) -> Result<Option<ProxyConfig>> {
    if !session_proxy.is_empty() {
        return explicit(session_proxy).map(Some);
    }
    for var in ["ALL_PROXY", "all_proxy"] {
        if let Some(v) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            return explicit(v.to_str().context("Invalid environment proxy")?).map(Some);
        }
    }
    Ok(None)
}

fn explicit(value: &str) -> Result<ProxyConfig> {
    parse(value).context("代理配置无效，请检查协议、主机和端口 / Invalid proxy. Use SOCKS5 or HTTP CONNECT with host and port")
}

// Only the outermost connection opens a local socket. Propagate the
// configured route through every jump, rejecting contradictory settings.
pub(crate) fn jump_route<'a>(
    target: &'a str,
    chain: &'a [crate::config::Session],
) -> Result<&'a str> {
    let mut route = target;
    for hop in chain {
        if hop.proxy.is_empty() {
            continue;
        }
        if !route.is_empty() && route != hop.proxy {
            bail!("目标和跳板机的代理不一致 / Conflicting target and jump proxies");
        }
        route = &hop.proxy;
    }
    if !route.is_empty() {
        explicit(route)?;
    }
    Ok(route)
}

/// Parse a proxy URL: `scheme://[user:pass@]host:port`.
fn parse(url: &str) -> Option<ProxyConfig> {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme, rest) = url.split_once("://").unwrap_or(("socks5", url));
    let kind = match scheme.to_ascii_lowercase().as_str() {
        "socks5" | "socks5h" | "socks" => ProxyKind::Socks5,
        "http" => ProxyKind::Http,
        _ => return None,
    };
    // Optional userinfo before '@'.
    let (auth, hostport) = match rest.rsplit_once('@') {
        Some((userinfo, hp)) => {
            let (u, p) = userinfo.split_once(':').unwrap_or((userinfo, ""));
            (Some((u.to_string(), Secret::new(p))), hp)
        }
        None => (None, rest),
    };
    if auth.as_ref().is_some_and(|(name, _)| name.is_empty()) {
        return None;
    }
    let hostport = hostport.strip_suffix('/').unwrap_or(hostport);
    let (host, port) = hostport.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let host = if let Some(ip) = host.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        ip.parse::<std::net::Ipv6Addr>().ok()?;
        ip
    } else {
        if !host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return None;
        }
        host
    };
    if host.is_empty() || port == 0 {
        return None;
    }
    Some(ProxyConfig {
        kind,
        host: host.to_string(),
        port,
        auth,
    })
}

/// Human-readable description of where we're connecting (for status messages).
pub fn describe(cfg: &ProxyConfig) -> String {
    let scheme = match cfg.kind {
        ProxyKind::Socks5 => "socks5",
        ProxyKind::Http => "http",
    };
    format!("{}://{}:{}", scheme, cfg.host, cfg.port)
}

/// Open a TCP stream to `target_host:target_port` through the proxy.
pub async fn connect(cfg: &ProxyConfig, target_host: &str, target_port: u16) -> Result<TcpStream> {
    match cfg.kind {
        ProxyKind::Socks5 => connect_socks5(cfg, target_host, target_port).await,
        ProxyKind::Http => connect_http(cfg, target_host, target_port).await,
    }
}

async fn connect_socks5(cfg: &ProxyConfig, host: &str, port: u16) -> Result<TcpStream> {
    use tokio_socks::tcp::Socks5Stream;
    let proxy = (cfg.host.as_str(), cfg.port);
    let target = (host, port);
    let stream = match &cfg.auth {
        Some((u, p)) => Socks5Stream::connect_with_password(proxy, target, u, p.as_str())
            .await
            .context("SOCKS5 proxy connect failed")?,
        None => Socks5Stream::connect(proxy, target)
            .await
            .context("SOCKS5 proxy connect failed")?,
    };
    // After the handshake the underlying socket is a transparent tunnel.
    Ok(stream.into_inner())
}

async fn connect_http(cfg: &ProxyConfig, host: &str, port: u16) -> Result<TcpStream> {
    let mut s = TcpStream::connect((cfg.host.as_str(), cfg.port))
        .await
        .with_context(|| format!("connect to HTTP proxy {}:{} failed", cfg.host, cfg.port))?;

    if host.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("Invalid CONNECT destination");
    }
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    let mut req = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if let Some((u, p)) = &cfg.auth {
        let token = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{}", p.as_str()));
        req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }
    req.push_str("Proxy-Connection: keep-alive\r\n\r\n");
    s.write_all(req.as_bytes())
        .await
        .context("write CONNECT to proxy")?;

    // Read response headers up to the blank line, bounded.
    let mut buf = Vec::with_capacity(256);
    let mut byte = [0u8; 1];
    loop {
        let n = s.read(&mut byte).await.context("read proxy response")?;
        if n == 0 {
            bail!("proxy closed the connection during CONNECT");
        }
        buf.push(byte[0]);
        if buf.ends_with(b"\r\n\r\n") {
            break;
        }
        if buf.len() > 8192 {
            bail!("proxy CONNECT response too large");
        }
    }
    let head = String::from_utf8_lossy(&buf);
    let status_line = head.lines().next().unwrap_or("");
    // Expect "HTTP/1.x 200 ...".
    let ok = status_line
        .split_whitespace()
        .nth(1)
        .map(|c| c == "200")
        .unwrap_or(false);
    if !ok
        || !matches!(
            status_line.split_whitespace().next(),
            Some("HTTP/1.0" | "HTTP/1.1")
        )
    {
        return Err(anyhow!("proxy CONNECT rejected"));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_bad_proxy_is_never_a_direct_route() {
        for bad in [
            " ",
            "invalid",
            "http://",
            "ftp://host:80",
            "socks5://a:0",
            "http://a:65536",
            "http://bad host:8080",
            "http://host/path:80",
            "https://host:443",
            "socks5://a:80\r\n",
        ] {
            assert!(resolve(bad).is_err());
        }
        let proxy = resolve("http://user:sample@proxy.invalid:3128")
            .unwrap()
            .unwrap();
        assert_eq!(describe(&proxy), "http://proxy.invalid:3128");
        assert!(matches!(resolve("127.0.0.1:1080"), Ok(Some(_))));
        assert!(matches!(resolve("socks5h://[::1]:1080"), Ok(Some(_))));
    }

    #[test]
    fn jumps_inherit_one_route_or_reject_conflicting_proxies() {
        let mut chain = vec![crate::config::Session::new_empty(); 2];
        let a = "socks5://a.invalid:1080";
        assert_eq!(jump_route(a, &chain).unwrap(), a);
        chain[1].proxy = a.into();
        assert_eq!(jump_route("", &chain).unwrap(), a);
        assert!(jump_route("http://b.invalid:3128", &chain).is_err());
        chain[0].proxy = "unsupported".into();
        assert!(jump_route("", &chain).is_err());
    }

    #[tokio::test]
    async fn rejected_connect_does_not_retry_the_destination_directly() {
        use tokio::net::TcpListener;
        let dest = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut s = crate::config::Session::new_empty();
        s.host = "127.0.0.1".into();
        s.port = dest.local_addr().unwrap().port();
        s.proxy = format!("http://{}", proxy.local_addr().unwrap());
        let (events, _rx) = tokio::sync::mpsc::unbounded_channel();
        let task = tokio::spawn(async move {
            let (mut stream, _) = proxy.accept().await.unwrap();
            let mut request = [0; 512];
            stream.read(&mut request).await.unwrap();
            assert!(request.starts_with(b"CONNECT "));
            stream
                .write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n")
                .await
                .unwrap();
        });
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            crate::ssh::test_session_auth(s, vec![], events),
        )
        .await
        .unwrap();
        assert!(result.is_err());
        task.await.unwrap();
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), dest.accept())
                .await
                .is_err()
        );
    }
}
