//! One transport policy for release metadata, speed tests and package bytes.
use anyhow::{ensure, Context, Result};
use std::time::Duration;

pub fn validate(value: &str) -> Result<()> {
    if matches!(value, "" | "system") {
        return Ok(());
    }
    let (scheme, address) = value.split_once("://").context("请填写协议、主机和端口")?;
    let (host, port) = address.rsplit_once(':').context("请填写代理端口")?;
    ensure!(
        matches!(scheme, "http" | "socks5")
            && !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            && port.parse::<u16>().is_ok_and(|p| p > 0),
        "代理地址无效，请使用主机名或 IPv4 和有效端口"
    );
    ureq::Proxy::new(value)?;
    Ok(())
}

#[cfg(windows)]
fn desktop_proxy() -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? == 0 {
        return None;
    }
    let raw: String = key.get_value("ProxyServer").ok()?;
    if !raw.contains('=') {
        return Some(raw);
    }
    for (key, scheme) in [("https=", "http"), ("http=", "http"), ("socks=", "socks5")] {
        if let Some(addr) = raw.split(';').find_map(|s| s.trim().strip_prefix(key)) {
            return Some(format!("{scheme}://{addr}"));
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn desktop_proxy() -> Option<String> {
    let data = std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .ok()?;
    let text = String::from_utf8(data.stdout).ok()?;
    let fields: std::collections::HashMap<_, _> = text
        .lines()
        .filter_map(|l| l.trim().split_once(" : "))
        .collect();
    for (kind, scheme) in [("HTTPS", "http"), ("HTTP", "http"), ("SOCKS", "socks5")] {
        let field = |suffix| fields.get(format!("{kind}{suffix}").as_str()).copied();
        if field("Enable") == Some("1") {
            return Some(format!("{scheme}://{}:{}", field("Proxy")?, field("Port")?));
        }
    }
    None
}

#[cfg(not(any(windows, target_os = "macos")))]
fn desktop_proxy() -> Option<String> {
    None
}

pub fn builder(value: &str) -> Result<ureq::AgentBuilder> {
    let mut agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .timeout_connect(Duration::from_secs(6));
    if value == "system" {
        let proxy = [
            "HTTPS_PROXY",
            "https_proxy",
            "ALL_PROXY",
            "all_proxy",
            "HTTP_PROXY",
            "http_proxy",
        ]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .or_else(desktop_proxy);
        if let Some(proxy) = proxy {
            agent = agent
                .proxy(ureq::Proxy::new(proxy).map_err(|_| anyhow::anyhow!("系统代理配置无效"))?);
        }
    } else if !value.is_empty() {
        validate(value)?;
        agent = agent.proxy(ureq::Proxy::new(value)?);
    }
    Ok(agent)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_proxy_requires_a_plain_address_and_valid_port() {
        for value in [
            "",
            "system",
            "http://localhost:3128",
            "socks5://127.0.0.1:1080",
        ] {
            validate(value).unwrap();
        }
        for value in [
            "https://proxy:80",
            "http://user:pass@proxy:80",
            "http://:80",
            "socks5://host:0",
            "socks5://host:65536",
            "http://proxy:80/path",
        ] {
            assert!(validate(value).is_err());
        }
    }
}
