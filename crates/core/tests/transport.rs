mod support;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use requestor_core::header::Header;
use requestor_core::method::HttpMethod;
use requestor_core::prepared::PreparedRequest;
use requestor_core::response::ResponseFormat;
use requestor_core::secret::Secret;
use requestor_core::settings::{ClientCertificate, ProxySettings, RequestSettings};
use requestor_core::transport::{
    Cancellation, HttpTransport, ReqwestTransport, StreamProgress, TransportError,
};
use support::{http_response, TestServer};

fn request(method: HttpMethod, url: String) -> PreparedRequest {
    PreparedRequest {
        grpc: None,
        method,
        url,
        headers: Vec::new(),
        body: None,
        body_source: Default::default(),
    }
}

fn transport(settings: &RequestSettings) -> ReqwestTransport {
    ReqwestTransport::new(settings).unwrap()
}

#[test]
fn sends_headers_and_reads_json_response() {
    let server = TestServer::spawn(|_| {
        http_response(
            "200 OK",
            &["Content-Type: application/json", "X-Reply: yes"],
            br#"{"ok":true}"#,
        )
    });
    let mut prepared = request(HttpMethod::Get, server.url("/items?a=1"));
    prepared.headers.push(Header::new("X-Custom", "42"));
    let response = transport(&RequestSettings::default())
        .send(prepared.clone())
        .unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.reason, "OK");
    assert_eq!(response.header("x-reply"), Some("yes"));
    assert_eq!(response.format(), ResponseFormat::Json);
    assert_eq!(response.body_text(), r#"{"ok":true}"#);
    let received = server.requests().remove(0).to_ascii_lowercase();
    assert!(received.starts_with("get /items?a=1 http/1.1"));
    assert!(received.contains("x-custom: 42"));
    assert!(received.contains("user-agent: requestor/"));
}

#[test]
fn sends_request_body_and_custom_method() {
    let server = TestServer::spawn(|_| http_response("201 Created", &[], b"done"));
    let mut prepared = request(
        HttpMethod::Custom("PURGE".to_string()),
        server.url("/cache"),
    );
    prepared.body = Some(b"payload".to_vec());
    let response = transport(&RequestSettings::default())
        .send(prepared.clone())
        .unwrap();
    assert_eq!(response.status, 201);
    let received = server.requests().remove(0);
    assert!(received.starts_with("PURGE /cache"));
    assert!(received.ends_with("payload"));
}

#[test]
fn follows_redirects_only_when_enabled() {
    let server = TestServer::spawn(|request| {
        if request.starts_with("GET /start") {
            http_response("302 Found", &["Location: /final"], b"")
        } else {
            http_response("200 OK", &[], b"arrived")
        }
    });
    let prepared = request(HttpMethod::Get, server.url("/start"));
    let followed = transport(&RequestSettings::default())
        .send(prepared.clone())
        .unwrap();
    assert_eq!(followed.body_text(), "arrived");
    let settings = RequestSettings {
        follow_redirects: false,
        ..RequestSettings::default()
    };
    let stopped = transport(&settings).send(prepared.clone()).unwrap();
    assert_eq!(stopped.status, 302);
    assert_eq!(stopped.header("location"), Some("/final"));
}

#[test]
fn redirect_loops_hit_the_limit() {
    let server = TestServer::spawn(|_| http_response("302 Found", &["Location: /again"], b""));
    let settings = RequestSettings {
        max_redirects: 3,
        ..RequestSettings::default()
    };
    let error = transport(&settings)
        .send(request(HttpMethod::Get, server.url("/again")))
        .unwrap_err();
    assert_eq!(error, TransportError::TooManyRedirects);
}

#[test]
fn caps_response_size_and_reports_truncation() {
    let server = TestServer::spawn(|_| http_response("200 OK", &[], &vec![b'x'; 10_000]));
    let settings = RequestSettings {
        max_response_bytes: 1_000,
        ..RequestSettings::default()
    };
    let response = transport(&settings)
        .send(request(HttpMethod::Get, server.url("/big")))
        .unwrap();
    assert_eq!(response.body.len(), 1_000);
    assert!(response.truncated);
    let whole = transport(&RequestSettings::default())
        .send(request(HttpMethod::Get, server.url("/big")))
        .unwrap();
    assert_eq!(whole.body.len(), 10_000);
    assert!(!whole.truncated);
}

#[test]
fn slow_servers_time_out() {
    let server = TestServer::spawn(|_| {
        std::thread::sleep(Duration::from_millis(1_500));
        http_response("200 OK", &[], b"late")
    });
    let settings = RequestSettings {
        request_timeout_ms: 200,
        ..RequestSettings::default()
    };
    let error = transport(&settings)
        .send(request(HttpMethod::Get, server.url("/slow")))
        .unwrap_err();
    assert_eq!(error, TransportError::Timeout);
}

#[test]
fn refused_connections_are_told_apart() {
    let address = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    };
    let error = transport(&RequestSettings::default())
        .send(request(HttpMethod::Get, format!("http://{address}/")))
        .unwrap_err();
    assert!(matches!(error, TransportError::ConnectionRefused(_)));
}

#[test]
fn cookies_are_replayed_only_when_enabled() {
    let server =
        TestServer::spawn(|_| http_response("200 OK", &["Set-Cookie: session=abc; Path=/"], b""));
    for (enabled, expected) in [(true, true), (false, false)] {
        let settings = RequestSettings {
            cookies_enabled: enabled,
            ..RequestSettings::default()
        };
        let client = transport(&settings);
        let prepared = request(HttpMethod::Get, server.url("/"));
        client.send(prepared.clone()).unwrap();
        client.send(prepared.clone()).unwrap();
        let requests = server.requests();
        let last = requests.last().unwrap().to_ascii_lowercase();
        assert_eq!(
            last.contains("cookie: session=abc"),
            expected,
            "enabled={enabled}"
        );
    }
}

#[test]
fn proxy_receives_absolute_requests_with_credentials() {
    let proxy = TestServer::spawn(|_| http_response("200 OK", &[], b"via-proxy"));
    let settings = RequestSettings {
        proxy: Some(ProxySettings {
            url: format!("http://{}", proxy.address),
            username: Some("user".to_string()),
            password: Some(Secret::new("pass")),
            bypass_hosts: Vec::new(),
        }),
        ..RequestSettings::default()
    };
    let response = transport(&settings)
        .send(request(
            HttpMethod::Get,
            "http://origin.invalid/page".to_string(),
        ))
        .unwrap();
    assert_eq!(response.body_text(), "via-proxy");
    let received = proxy.requests().remove(0).to_ascii_lowercase();
    assert!(received.starts_with("get http://origin.invalid/page"));
    assert!(received.contains("proxy-authorization: basic dxnlcjpwyxnz"));
}

#[test]
fn invalid_proxy_url_is_a_settings_error() {
    let settings = RequestSettings {
        proxy: Some(ProxySettings {
            url: "not a url".to_string(),
            username: None,
            password: None,
            bypass_hosts: Vec::new(),
        }),
        ..RequestSettings::default()
    };
    assert!(matches!(
        ReqwestTransport::new(&settings),
        Err(TransportError::InvalidSettings(_))
    ));
}

fn tls_fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/tls")
        .join(name)
}

fn with_certificate(certificate_path: std::path::PathBuf, key: &str) -> RequestSettings {
    RequestSettings {
        client_certificates: vec![ClientCertificate {
            host: "127.0.0.1".to_string(),
            certificate_path,
            key_path: Some(tls_fixture(key)),
        }],
        ..RequestSettings::default()
    }
}

#[test]
fn client_certificates_load_and_plain_http_still_works() {
    let server = TestServer::spawn(|_| http_response("200 OK", &[], b"plain"));
    let settings = with_certificate(tls_fixture("client.crt"), "client.key");
    let response = transport(&settings)
        .send(request(HttpMethod::Get, server.url("/")))
        .unwrap();
    assert_eq!(response.body, b"plain");
}

#[test]
fn unusable_client_certificates_fail_only_matching_requests() {
    for (certificate, key) in [
        (tls_fixture("client.key"), "client.key"),
        (tls_fixture("missing.crt"), "client.key"),
    ] {
        let server = TestServer::spawn(|_| http_response("200 OK", &[], b"plain"));
        let transport = transport(&with_certificate(certificate, key));
        let plain = transport.send(request(HttpMethod::Get, server.url("/")));
        assert_eq!(plain.unwrap().body, b"plain");
        let secure = request(HttpMethod::Get, "https://127.0.0.1:1/".to_string());
        match transport.send(secure) {
            Err(TransportError::InvalidSettings(reason)) => {
                assert!(
                    reason.starts_with("client certificate for 127.0.0.1"),
                    "{reason}"
                )
            }
            other => panic!("expected a settings error, got {other:?}"),
        }
    }
}

#[test]
fn event_streams_report_their_head_and_every_chunk() {
    let server = TestServer::spawn(|_| {
        http_response(
            "200 OK",
            &["Content-Type: text/event-stream"],
            b"data: one\n\ndata: two\n\n",
        )
    });
    let mut opened = None;
    let mut received = Vec::new();
    let response = transport(&RequestSettings::default())
        .send_cancellable(
            request(HttpMethod::Get, server.url("/events")),
            &Cancellation::default(),
            &mut |progress| match progress {
                StreamProgress::Opened(head) => opened = Some(head.status),
                StreamProgress::Received(bytes) => received.extend_from_slice(bytes),
                StreamProgress::Message(message) => panic!("unexpected message {message}"),
            },
        )
        .unwrap();
    assert_eq!(opened, Some(200));
    assert_eq!(received, b"data: one\n\ndata: two\n\n");
    assert_eq!(response.body, received);
}

#[test]
fn ordinary_responses_report_no_stream_progress() {
    let server = TestServer::spawn(|_| http_response("200 OK", &[], b"plain"));
    let mut calls = 0;
    transport(&RequestSettings::default())
        .send_cancellable(
            request(HttpMethod::Get, server.url("/")),
            &Cancellation::default(),
            &mut |_| calls += 1,
        )
        .unwrap();
    assert_eq!(calls, 0);
}

#[test]
fn a_quiet_event_stream_ends_with_a_timeout_after_reporting_what_came() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/events", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        let _ = stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\ndata: one\n\n");
        std::thread::sleep(Duration::from_millis(1_500));
    });
    let settings = RequestSettings {
        request_timeout_ms: 300,
        ..RequestSettings::default()
    };
    let mut received = Vec::new();
    let error = transport(&settings)
        .send_cancellable(
            request(HttpMethod::Get, url),
            &Cancellation::default(),
            &mut |progress| {
                if let StreamProgress::Received(bytes) = progress {
                    received.extend_from_slice(bytes);
                }
            },
        )
        .unwrap_err();
    assert_eq!(error, TransportError::Timeout);
    assert_eq!(received, b"data: one\n\n");
}

#[test]
fn unknown_hosts_are_told_apart() {
    let settings = RequestSettings {
        use_system_proxy: false,
        ..RequestSettings::default()
    };
    let error = transport(&settings)
        .send(request(
            HttpMethod::Get,
            "http://no-such-host.invalid/".to_string(),
        ))
        .unwrap_err();
    assert!(matches!(error, TransportError::HostNotFound(_)), "{error}");
}

#[test]
fn an_unreachable_proxy_is_blamed_instead_of_the_server() {
    let address = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    };
    let settings = RequestSettings {
        proxy: Some(ProxySettings {
            url: format!("http://{address}"),
            ..ProxySettings::default()
        }),
        ..RequestSettings::default()
    };
    for scheme in ["http", "https"] {
        let error = transport(&settings)
            .send(request(
                HttpMethod::Get,
                format!("{scheme}://example.test/"),
            ))
            .unwrap_err();
        assert!(matches!(error, TransportError::Proxy(_)), "{error}");
    }
}
