mod grpc_support;

use std::time::Duration;

use grpc_support::{GrpcServer, Script};
use requestor_core::collection::{Body, Request, Url};
use requestor_core::error::CoreError;
use requestor_core::prepared::{CodeLanguage, PreparedRequest};
use requestor_core::protobuf::ProtoSchema;
use requestor_core::response::{HttpResponse, StatusClass};
use requestor_core::settings::RequestSettings;
use requestor_core::transport::{
    Cancellation, HttpTransport, ReqwestTransport, StreamProgress, TransportError,
};
use requestor_core::variables::VariableScope;
use serde_json::json;

const SCHEMA: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/protobuf/greeter.proto"
);
const GRPC: (&str, &str) = ("content-type", "application/grpc");
const ADA: &[u8] = b"\0\0\0\0\x05\x0a\x03Ada";
const HI: &[u8] = b"\0\0\0\0\x04\x0a\x02Hi";
const YO: &[u8] = b"\0\0\0\0\x04\x0a\x02Yo";

fn request(server: &str, method: &str, text: &str) -> Request {
    let mut body = Body::raw(text, Some("json"));
    body.extra.insert(
        "protobuf".to_string(),
        json!({ "src": SCHEMA, "message": "", "method": method }),
    );
    let mut request = Request::new("GET", Url::Raw(server.to_string()));
    request.body = Some(body);
    request
}

fn prepare(server: &str, method: &str, text: &str) -> Result<PreparedRequest, CoreError> {
    let settings = RequestSettings::default();
    PreparedRequest::from_request(
        &request(server, method, text),
        &VariableScope::default(),
        &settings,
    )
}

fn transport(settings: RequestSettings) -> ReqwestTransport {
    ReqwestTransport::new(&RequestSettings {
        use_system_proxy: false,
        ..settings
    })
    .unwrap()
}

fn call(method: &str, script: Script) -> Result<HttpResponse, TransportError> {
    let server = GrpcServer::answering(script);
    let prepared = prepare(&server.address, method, r#"{"name":"Ada"}"#).unwrap();
    let answer = transport(RequestSettings::default()).send(prepared);
    assert_eq!(server.received(), ADA);
    answer
}

fn answering(data: &[&[u8]], trailers: &[(&'static str, &'static str)]) -> Script {
    Script {
        headers: vec![GRPC],
        data: data.iter().map(|part| part.to_vec()).collect(),
        trailers: Some(trailers.to_vec()),
        stays_open: false,
    }
}

#[test]
fn services_are_read_from_the_schema() {
    let schema = ProtoSchema::load(SCHEMA.as_ref()).unwrap();
    let methods: Vec<_> = schema
        .methods()
        .iter()
        .map(|method| {
            (
                method.path.as_str(),
                method.input.as_str(),
                method.client_streaming,
                method.server_streaming,
            )
        })
        .collect();
    let hello = "hello.v1.HelloRequest";
    let empty = "google.protobuf.Empty";
    assert_eq!(
        methods,
        [
            ("hello.v1.Greeter/SayHello", hello, false, false),
            ("hello.v1.Greeter/Watch", hello, false, true),
            ("hello.v1.Greeter/Collect", hello, true, false),
            ("hello.v1.Greeter/Chat", hello, true, true),
            ("hello.v1.Greeter/Ping", empty, false, false),
        ]
    );
}

#[test]
fn a_call_is_addressed_and_framed() {
    let prepared = prepare(
        "grpc://h:1/",
        "hello.v1.Greeter/SayHello",
        r#"{"name":"Ada"}"#,
    )
    .unwrap();
    assert_eq!(prepared.method.as_str(), "POST");
    assert_eq!(prepared.url, "http://h:1/hello.v1.Greeter/SayHello");
    assert_eq!(prepared.header("content-type"), Some("application/grpc"));
    assert_eq!(prepared.header("te"), Some("trailers"));
    assert_eq!(prepared.body.as_deref(), Some(ADA));
    let curl = prepared.to_curl_with_secrets();
    assert!(curl.contains("--http2-prior-knowledge"), "{curl}");
    let python = prepared.to_code_with_secrets(CodeLanguage::Python);
    assert!(python.starts_with("# gRPC"), "{python}");
}

#[test]
fn a_list_becomes_several_messages_only_for_a_client_stream() {
    let text = r#"[{"name":"Ada"},{"name":"Ada"}]"#;
    let prepared = prepare("h", "hello.v1.Greeter/Collect", text).unwrap();
    assert_eq!(prepared.body, Some([ADA, ADA].concat()));
    assert!(prepare("h", "hello.v1.Greeter/SayHello", text).is_err());
}

#[test]
fn a_missing_or_unknown_method_is_explained() {
    for (method, expected) in [
        ("", "choose the gRPC method"),
        ("hello.v1.Greeter/Gone", "no gRPC method"),
    ] {
        let reason = prepare("h", method, "{}").unwrap_err().to_string();
        assert!(reason.contains(expected), "{reason}");
    }
}

#[test]
fn a_reply_is_read_as_json_with_its_status() {
    let script = answering(&[&HI[..3], &HI[3..]], &[("grpc-status", "0")]);
    let response = call("hello.v1.Greeter/SayHello", script).unwrap();
    assert_eq!(response.body_text(), r#"{"text":"Hi"}"#);
    assert_eq!(response.header("grpc-status"), Some("0"));
    assert_eq!(response.status_class(), StatusClass::Success);
    assert!(!response.is_client_or_server_error());
}

#[test]
fn streamed_replies_are_a_list() {
    let both = [HI, YO].concat();
    let script = answering(&[&both], &[("grpc-status", "0")]);
    let response = call("hello.v1.Greeter/Watch", script).unwrap();
    assert_eq!(response.body_text(), r#"[{"text":"Hi"},{"text":"Yo"}]"#);
}

#[test]
fn a_failed_call_is_an_error_even_when_http_is_ok() {
    let script = Script {
        headers: vec![GRPC, ("grpc-status", "5"), ("grpc-message", "no%20Ada")],
        data: Vec::new(),
        trailers: None,
        stays_open: false,
    };
    let response = call("hello.v1.Greeter/SayHello", script).unwrap();
    assert_eq!(response.status, 200);
    assert!(response.body.is_empty());
    assert!(response.is_client_or_server_error());
    let status = response.grpc_status().unwrap();
    assert_eq!(status.summary(), "5 NOT_FOUND: no Ada");
}

#[test]
fn an_answer_that_is_not_grpc_is_shown_as_it_came() {
    let script = Script {
        headers: vec![("content-type", "text/html")],
        data: vec![b"<p>proxy</p>".to_vec()],
        trailers: Some(Vec::from([("x-end", "1")])),
        stays_open: false,
    };
    let response = call("hello.v1.Greeter/SayHello", script).unwrap();
    assert_eq!(response.body_text(), "<p>proxy</p>");
    assert_eq!(response.grpc_status(), None);
}

#[test]
fn a_reply_of_another_type_is_refused_clearly() {
    let script = answering(&[b"\0\0\0\0\x02\x0a\x05"], &[("grpc-status", "0")]);
    let error = call("hello.v1.Greeter/SayHello", script).unwrap_err();
    assert!(matches!(error, TransportError::UnreadableReply(_)));
}

fn open_call(method: &str, data: Vec<Vec<u8>>) -> (GrpcServer, PreparedRequest) {
    let server = GrpcServer::answering(Script {
        headers: vec![GRPC],
        data,
        trailers: None,
        stays_open: true,
    });
    let prepared = prepare(&server.address, method, r#"{"name":"Ada"}"#).unwrap();
    (server, prepared)
}

#[test]
fn a_timeout_keeps_the_messages_of_a_stream() {
    let (_server, prepared) = open_call("hello.v1.Greeter/Watch", vec![HI.to_vec()]);
    let response = transport(RequestSettings {
        request_timeout_ms: 400,
        ..RequestSettings::default()
    })
    .send(prepared)
    .unwrap();
    assert_eq!(response.body_text(), r#"[{"text":"Hi"}]"#);
    assert_eq!(response.grpc_status().unwrap().name(), "DEADLINE_EXCEEDED");
}

#[test]
fn streamed_messages_are_told_as_they_arrive() {
    let (_server, prepared) = open_call("hello.v1.Greeter/Watch", vec![HI.to_vec(), YO.to_vec()]);
    let cancellation = Cancellation::default();
    let mut told = Vec::new();
    let ended = transport(RequestSettings::default()).send_within(
        prepared,
        None,
        &cancellation,
        &mut |progress| {
            if let StreamProgress::Message(message) = progress {
                told.push(message.to_string());
            }
            if told.len() == 2 {
                cancellation.cancel();
            }
        },
    );
    assert_eq!(ended.unwrap_err(), TransportError::Cancelled);
    assert_eq!(told, [r#"{"text":"Hi"}"#, r#"{"text":"Yo"}"#]);
}

#[test]
fn a_silent_server_times_out_and_can_be_cancelled() {
    let (_server, prepared) = open_call("hello.v1.Greeter/SayHello", Vec::new());
    let transport = transport(RequestSettings::default());
    let cancellation = Cancellation::default();
    let short = Some(Duration::from_millis(200));
    let timed_out = transport.send_within(prepared, short, &cancellation, &mut |_| {});
    assert_eq!(timed_out.unwrap_err(), TransportError::Timeout);

    let (_server, prepared) = open_call("hello.v1.Greeter/SayHello", Vec::new());
    cancellation.cancel();
    let cancelled = transport.send_within(prepared, None, &cancellation, &mut |_| {});
    assert_eq!(cancelled.unwrap_err(), TransportError::Cancelled);
}

#[test]
fn a_long_stream_stops_at_the_response_limit() {
    let (_server, prepared) = open_call("hello.v1.Greeter/Watch", vec![HI.repeat(3)]);
    let response = transport(RequestSettings {
        max_response_bytes: HI.len() * 2 + 1,
        ..RequestSettings::default()
    })
    .send(prepared)
    .unwrap();
    assert!(response.truncated);
    assert_eq!(response.grpc_status(), None);
    assert!(!response.is_client_or_server_error());
    assert_eq!(response.body_text(), r#"[{"text":"Hi"},{"text":"Hi"}]"#);
}
