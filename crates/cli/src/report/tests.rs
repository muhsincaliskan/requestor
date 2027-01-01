use std::time::Duration;

use requestor_core::collection::{Request, Url};
use requestor_core::environment::Environment;
use requestor_core::header::Header;
use requestor_core::secret::REDACTED;
use requestor_core::settings::RequestSettings;
use requestor_core::variables::VariableScope;

use super::*;

fn prepared() -> PreparedRequest {
    let request = Request::new("GET", Url::Raw("http://h/p?token=s3cret".to_string()));
    PreparedRequest::from_request(&request, &VariableScope::new(), &RequestSettings::default())
        .unwrap()
}

fn line() -> RequestLine {
    RequestLine::from(&prepared(), &Redactor::default())
}

fn response(status: u16) -> HttpResponse {
    HttpResponse {
        status,
        reason: String::new(),
        version: String::new(),
        headers: Vec::new(),
        body: vec![0; 5],
        truncated: false,
        elapsed: Duration::from_millis(12),
        timing: None,
    }
}

#[test]
fn success_covers_2xx_and_3xx() {
    let statuses = [
        (200, true),
        (302, true),
        (399, true),
        (400, false),
        (500, false),
    ];
    for (status, expected) in statuses {
        let report = RequestReport::from_response("n", &line(), &response(status));
        assert_eq!(report.is_success(), expected, "status {status}");
    }
}

#[test]
fn text_line_shows_method_url_status_time_and_size_without_secrets() {
    let report = RequestReport::from_response("List", &line(), &response(200));
    assert_eq!(
        report.to_text(),
        format!("List: GET http://h/p?token={REDACTED} -> 200 12 ms 5 B")
    );
}

#[test]
fn json_line_describes_responses_and_failures() {
    let report = RequestReport::from_response("List", &line(), &response(404));
    assert_eq!(
        report.to_json(),
        format!(
            r#"{{"name":"List","method":"GET","url":"http://h/p?token={REDACTED}","ok":false,"status":404,"elapsed_ms":12,"bytes":5}}"#
        )
    );
    let failure = RequestReport::failed("Boom", None, "the request timed out");
    assert!(!failure.is_success());
    assert_eq!(
        failure.to_json(),
        r#"{"name":"Boom","method":"-","url":"-","ok":false,"error":"the request timed out"}"#
    );
}

#[test]
fn a_refused_grpc_call_is_a_failure_with_its_reason() {
    let environment = Environment::from_json(
        r#"{"name":"E","values":[{"key":"token","value":"s3cret-token","type":"secret"}]}"#,
    )
    .unwrap();
    let scope = VariableScope::layered(&[], &[], Some(&environment), &[]);
    let mut refused = response(200);
    refused.headers = vec![
        Header::new("content-type", "application/grpc"),
        Header::new("grpc-status", "5"),
        Header::new("grpc-message", "gone for s3cret-token"),
    ];
    let report = RequestReport::from_response("Get", &line(), &refused)
        .redacted(&Redactor::for_request(&scope, None));
    assert!(!report.is_success());
    assert!(report
        .to_text()
        .contains(&format!("gRPC 5 NOT_FOUND: gone for {REDACTED} 12 ms")));
    assert!(report
        .to_json()
        .contains(r#""grpc_status":5,"grpc_message":"gone for "#));
}
