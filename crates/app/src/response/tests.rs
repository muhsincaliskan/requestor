use std::time::Duration;

use requestor_core::header::Header;
use requestor_core::response::{HttpResponse, ResponseFormat};

use super::{BodyLayout, ResponseView};

fn response(content_type: &str, body: &[u8]) -> HttpResponse {
    HttpResponse {
        status: 200,
        reason: "OK".to_string(),
        version: "HTTP/1.1".to_string(),
        headers: vec![
            Header::new("Content-Type", content_type),
            Header::new("Set-Cookie", "a=1"),
            Header::new("set-cookie", "b=2"),
        ],
        body: body.to_vec(),
        truncated: false,
        elapsed: Duration::from_millis(12),
        timing: None,
    }
}

#[test]
fn json_is_laid_out_for_display_and_the_raw_body_is_kept() {
    let mut view = ResponseView::from_response(response("application/json", b"{\"a\":1}"), true);
    assert_eq!(view.format, ResponseFormat::Json);
    assert_eq!(view.display().row_count(), 3);
    assert_eq!(view.body_bytes(), b"{\"a\":1}");
    view.set_layout(BodyLayout::Raw);
    assert_eq!(view.display().row_count(), 1);
}

#[test]
fn the_display_copy_can_be_released_and_rebuilt() {
    let mut view = ResponseView::from_response(response("text/plain", b"a\nb"), true);
    assert!(!view.holds_display());
    assert_eq!(view.display().row_count(), 2);
    view.release_display();
    assert!(!view.holds_display());
    assert_eq!(view.display().row(1), "b");
}

#[test]
fn format_detection_can_be_turned_off_and_binary_is_not_rendered() {
    let mut plain = ResponseView::from_response(response("application/json", b"{\"a\":1}"), false);
    assert_eq!(plain.format, ResponseFormat::Text);
    assert_eq!(plain.display().row_count(), 1);
    let mut binary =
        ResponseView::from_response(response("image/png", &[0x89, 0x50, 0xff, 0x00]), true);
    assert_eq!(binary.format, ResponseFormat::Binary);
    assert_eq!(binary.display().row(0), "Binary response body");
    assert_eq!(binary.size_bytes(), 4);
}

#[test]
fn cookies_are_read_from_every_set_cookie_header() {
    let view = ResponseView::from_response(response("text/plain", b""), true);
    assert_eq!(view.cookies().collect::<Vec<_>>(), ["a=1", "b=2"]);
}

const ITEMS: &[u8] = br#"{"items":[{"id":1,"name":"a"},{"id":2,"name":"b"}],"total":2}"#;

#[test]
fn one_field_finds_text_and_filters_with_a_path() {
    let mut view = ResponseView::from_response(response("application/json", br#"{"a":1}"#), true);
    view.look_up("$.a".to_string());
    assert!(view.is_filtering_by_path());
    assert_eq!(view.filter_result_count(), Some(1));
    view.look_up("a".to_string());
    assert!(!view.is_filtering_by_path());
    assert_eq!(view.lookup_text(), "a");
    assert_eq!(view.searched_display().search.position(), Some((1, 1)));
}

#[test]
fn a_remembered_filter_waits_while_the_response_is_not_json() {
    let mut json = ResponseView::from_response(response("application/json", ITEMS), true);
    json.look_up("$.items".to_string());
    let mut page = ResponseView::from_response(response("text/html", b"<p>$.items</p>"), true)
        .with_presentation(Some(json.take_presentation()));
    assert_eq!(page.lookup_text(), "");
    page.look_up("items".to_string());
    assert_eq!(page.lookup_text(), "items");
    let json = ResponseView::from_response(response("application/json", ITEMS), true)
        .with_presentation(Some(page.take_presentation()));
    assert_eq!(json.lookup_text(), "$.items");
}

#[test]
fn a_response_too_large_to_compare_gives_up_its_body() {
    let large = vec![b'a'; 3 * super::BYTES_PER_MEGABYTE];
    let mut view = ResponseView::from_response(response("text/plain", &large), true);
    view.keep_only_for_comparison();
    assert_eq!(view.size_bytes(), 0);
    assert!(view.into_comparison_base().is_none());
    let mut small = ResponseView::from_response(response("text/plain", b"a"), true);
    small.keep_only_for_comparison();
    assert!(small.into_comparison_base().is_some());
}

#[test]
fn a_json_filter_replaces_the_shown_body_until_it_is_cleared() {
    let mut view = ResponseView::from_response(response("application/json", ITEMS), true);
    assert!(view.is_inspectable());
    view.set_filter("$.items[*].id".to_string());
    assert_eq!(view.filter_result_count(), Some(2));
    assert_eq!(view.display().text(), "[\n  1,\n  2\n]");
    view.set_layout(BodyLayout::Raw);
    assert_eq!(view.display().text(), "[1,2]");
    view.set_filter(String::new());
    assert_eq!(view.display().text(), std::str::from_utf8(ITEMS).unwrap());
}

#[test]
fn an_invalid_filter_keeps_the_body_and_reports_where_it_failed() {
    let mut view = ResponseView::from_response(response("application/json", ITEMS), true);
    view.set_filter("$.items[".to_string());
    assert_eq!(
        view.inspection().error().map(|error| error.position),
        Some(9)
    );
    assert!(!view.inspection().is_filtering());
    assert_eq!(view.display().row_count(), 13);
}

#[test]
fn the_tree_follows_the_filter_and_is_released_with_the_display() {
    let mut view = ResponseView::from_response(response("application/json", ITEMS), true);
    view.set_layout(BodyLayout::Tree);
    assert_eq!(view.json_tree().map(|root| root.child_count()), Some(2));
    view.set_filter("$..name".to_string());
    assert_eq!(
        view.json_tree().map(|root| root.summary()),
        Some("[2]".to_string())
    );
    view.release_display();
    assert_eq!(view.filter_result_count(), Some(2));
}

#[test]
fn a_body_that_is_not_json_has_no_tree_or_filter_results() {
    let mut view = ResponseView::from_response(response("application/json", b"{oops"), true);
    view.set_filter("$.a".to_string());
    assert_eq!(view.filter_result_count(), None);
    assert!(view.json_tree().is_none());
    assert_eq!(view.display().text(), "{\n  oops");
}

#[test]
fn typing_an_unfinished_filter_keeps_the_last_result() {
    let mut view = ResponseView::from_response(response("application/json", ITEMS), true);
    view.set_filter("$.total".to_string());
    assert_eq!(view.display().text(), "[\n  2\n]");
    view.set_filter("$.total[".to_string());
    assert!(view.inspection().error().is_some());
    assert!(view.holds_display());
    assert_eq!(view.display().text(), "[\n  2\n]");
    view.set_filter(" $.total ".to_string());
    assert!(view.holds_display());
}

#[test]
fn a_saved_json_body_follows_the_chosen_layout_and_filter() {
    let body = br#"{"items":[1,2]}"#;
    let mut view = ResponseView::from_response(response("application/json", body), true);
    let file = view.file_named_after("api/users");
    assert_eq!(file.name, "api_users.json");
    assert_eq!(file.contents, b"{\n  \"items\": [\n    1,\n    2\n  ]\n}");

    view.set_layout(BodyLayout::Raw);
    assert_eq!(view.file_named_after("api/users").contents, body);
    view.set_filter("$.items[1]".to_string());
    assert_eq!(view.file_named_after("api/users").contents, b"[2]");
}

#[test]
fn bodies_without_a_layout_are_saved_byte_for_byte() {
    let latin_text = b"caf\xe9";
    let mut text = ResponseView::from_response(response("text/plain", latin_text), true);
    assert_eq!(text.file_named_after(" ").name, "response.txt");
    assert_eq!(text.file_named_after(" ").contents, latin_text);

    let latin_json = b"{\"a\":\"\xe9\"}";
    let mut json = ResponseView::from_response(response("application/json", latin_json), true);
    assert_eq!(json.file_named_after("list").contents, latin_json);

    let pixels = [0x89, 0x50, 0xff, 0x00];
    let mut image = ResponseView::from_response(response("image/png", &pixels), true);
    assert_eq!(image.file_named_after("logo").name, "logo.png");
    assert_eq!(image.file_named_after("logo").contents, pixels);
}

#[test]
fn describing_a_response_file_never_prints_its_contents() {
    let mut view = ResponseView::from_response(response("text/plain", b"token-value"), true);
    let described = format!("{:?}", view.file_named_after("login"));
    assert!(!described.contains("token-value"));
    assert!(described.contains("bytes: 11"));
}

#[test]
fn turning_format_detection_off_keeps_the_file_extension_and_the_received_bytes() {
    let body = b"{\"a\":1}";
    let mut view = ResponseView::from_response(response("application/json", body), false);
    let file = view.file_named_after("list");
    assert_eq!(file.name, "list.json");
    assert_eq!(file.contents, body);
}
