use super::*;
use std::net::TcpListener;
use std::thread;
use std::time::Instant;

fn server(responses: Vec<String>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let thread = thread::spawn(move || {
        for response in responses {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "missing update request");
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            // A read timeout is not a failure: it means the client has not sent
            // the whole request yet, and on a machine running the rest of the
            // suite at the same time that is expected rather than exceptional.
            let deadline = Instant::now() + Duration::from_secs(30);
            while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(0) => panic!("the update request ended before its headers did"),
                    Ok(count) => request.extend_from_slice(&buffer[..count]),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "incomplete update request");
                    }
                    Err(error) => panic!("{error}"),
                }
            }
            assert!(String::from_utf8(request)
                .unwrap()
                .to_lowercase()
                .contains("user-agent: yoocli-update-check"));
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
    (url, thread)
}

fn response(status: u16, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Test\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    )
}

#[test]
fn manifest_checks_do_not_need_the_api_even_during_a_cooldown() {
    let body = release_body().to_string().replace("0.8.0", "99.0.0");
    let (manifest, server) = server(vec![response(200, "", &body)]);
    let cooldown = Mutex::new(Some(SystemTime::now() + Duration::from_secs(3600)));
    let release = check_release(&manifest, "http://127.0.0.1:0", &cooldown)
        .unwrap()
        .unwrap();
    assert_eq!(release.tag_name, "v99.0.0");
    assert!(release.windows_installer().is_ok());
    server.join().unwrap();
}

#[test]
fn current_manifest_does_not_fall_back_to_the_api() {
    let mut body = release_body();
    body["tag_name"] = env!("CARGO_PKG_VERSION").into();
    let (manifest, server) = server(vec![response(200, "", &body.to_string())]);
    assert!(
        check_release(&manifest, "http://127.0.0.1:0", &Mutex::new(None))
            .unwrap()
            .is_none()
    );
    server.join().unwrap();
}

#[test]
fn absent_manifest_uses_the_legacy_api_after_cooldown_expires() {
    let (manifest, manifest_server) = server(vec![response(404, "", "")]);
    let (api, api_server) = server(vec![response(200, "", &release_body().to_string())]);
    let cooldown = Mutex::new(Some(UNIX_EPOCH));
    assert!(check_release(&manifest, &api, &cooldown).is_ok());
    manifest_server.join().unwrap();
    api_server.join().unwrap();
}

#[test]
fn invalid_manifest_and_http_errors_do_not_silently_use_the_api() {
    for reply in [
        response(200, "", "invalid json"),
        response(403, "", ""),
        response(500, "", ""),
    ] {
        let (manifest, server) = server(vec![reply]);
        let error = check_release(&manifest, "http://127.0.0.1:0", &Mutex::new(None)).unwrap_err();
        assert!(!format!("{error:#}").contains("Could not check GitHub releases"));
        server.join().unwrap();
    }
}

#[test]
fn repeated_checks_respect_api_reset_time() {
    let reset = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 3600;
    let headers = format!("X-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: {reset}\r\n");
    let (manifest, manifest_server) = server(vec![response(404, "", ""); 2]);
    let (api, api_server) = server(vec![response(403, &headers, "API rate limit exceeded")]);
    let cooldown = Mutex::new(None);
    for _ in 0..2 {
        let error = check_release(&manifest, &api, &cooldown).unwrap_err();
        assert_eq!(
            error.downcast_ref::<RateLimited>().unwrap().retry_at,
            UNIX_EPOCH + Duration::from_secs(reset)
        );
    }
    manifest_server.join().unwrap();
    api_server.join().unwrap();
}

#[test]
fn retry_after_takes_priority_and_unknown_limits_wait_a_minute() {
    let now = UNIX_EPOCH + Duration::from_secs(1_000);
    let reply: ureq::Response = response(
        403,
        "Retry-After: 120\r\nX-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: 1100\r\n",
        "",
    )
    .parse()
    .unwrap();
    assert_eq!(
        rate_limit(&reply, now).unwrap().retry_at,
        now + Duration::from_secs(120)
    );
    let reply: ureq::Response = response(429, "", "").parse().unwrap();
    assert_eq!(
        rate_limit(&reply, now).unwrap().retry_at,
        now + Duration::from_secs(60)
    );
    let reply: ureq::Response = response(403, "", "Forbidden").parse().unwrap();
    assert!(rate_limit(&reply, now).is_none());
}

#[test]
fn retry_after_accepts_http_dates_and_expired_reset_waits_a_minute() {
    let now = UNIX_EPOCH;
    let reply: ureq::Response = response(429, "Retry-After: Thu, 01 Jan 1970 00:02:00 GMT\r\n", "")
        .parse()
        .unwrap();
    assert_eq!(
        rate_limit(&reply, now).unwrap().retry_at,
        now + Duration::from_secs(120)
    );
    let reply: ureq::Response = response(
        403,
        "X-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: 0\r\n",
        "",
    )
    .parse()
    .unwrap();
    assert_eq!(
        rate_limit(&reply, now).unwrap().retry_at,
        now + Duration::from_secs(60)
    );
}

#[test]
fn mirror_can_announce_an_update_but_cannot_authorize_an_installer() {
    let body = release_body().to_string().replace("0.8.0", "99.0.0");
    let (mirror, server) = server(vec![response(200, "", &body)]);
    let agent = network::builder("").unwrap().build();
    let release = discover(&agent, "http://127.0.0.1:0/manifest", "", &Mutex::new(None),
        &[format!("{mirror}/")]).unwrap().unwrap();
    server.join().unwrap();
    assert_eq!(release.tag_name, "v99.0.0");
    assert!(release.assets.is_empty());
}

#[test]
fn current_mirror_version_does_not_require_a_second_direct_connection() {
    let body = release_body().to_string().replace("0.8.0", env!("CARGO_PKG_VERSION"));
    let (mirror, server) = server(vec![response(200, "", &body)]);
    let agent = network::builder("").unwrap().build();
    assert!(discover(&agent, "http://127.0.0.1:0/manifest", "", &Mutex::new(None),
        &[format!("{mirror}/")]).unwrap().is_none());
    server.join().unwrap();
}

#[test]
fn update_requests_use_the_configured_http_and_socks5_tunnels() {
    use std::io::{BufRead, BufReader};
    for scheme in ["http", "socks5"] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = format!("{scheme}://{}", listener.local_addr().unwrap());
        let agent = network::builder(&proxy).unwrap().build();
        let url = if scheme == "http" { "https://127.0.0.1:9/latest.json" } else { "http://127.0.0.1:9/latest.json" };
        let client = thread::spawn(move || request(&agent, url));
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut stream = loop {
            if let Ok((socket, _)) = listener.accept() { break socket; }
            assert!(Instant::now() < deadline && !client.is_finished(), "missing {scheme} connection");
            thread::sleep(Duration::from_millis(10));
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let headers = |stream: &mut std::net::TcpStream| {
            let mut reader = BufReader::new(stream);
            let mut lines = String::new();
            while !lines.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut lines).unwrap(), 0);
            }
            lines
        };
        if scheme == "http" {
            assert!(headers(&mut stream).starts_with("CONNECT 127.0.0.1:9 "));
            // Reject the HTTPS tunnel before TLS. A proxy failure must not
            // cause the updater to bypass the configured route.
            stream.write_all(response(403, "", "").as_bytes()).unwrap();
            assert!(client.join().unwrap().is_err());
            continue;
        } else {
            let mut hello = [0; 3];
            stream.read_exact(&mut hello).unwrap();
            assert_eq!(hello, [5, 1, 0]);
            stream.write_all(&[5, 0]).unwrap();
            let mut destination = [0; 10];
            stream.read_exact(&mut destination).unwrap();
            assert_eq!(destination, [5, 1, 0, 1, 127, 0, 0, 1, 0, 9]);
            stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 9]).unwrap();
        }
        assert!(headers(&mut stream).contains("/latest.json"));
        stream.write_all(response(200, "", "ok").as_bytes()).unwrap();
        assert_eq!(client.join().unwrap().unwrap().into_string().unwrap(), "ok");
    }
}
