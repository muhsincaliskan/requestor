use serde_json::{json, Value};

use super::parse;

fn problem(text: &str) -> (usize, usize, String) {
    let problem = parse(text).unwrap_err();
    (problem.place.line, problem.place.column, problem.reason)
}

#[test]
fn plain_scalars_follow_the_core_schema() {
    let text =
        "a: 1\nb: -2.5\nc: true\nd: ~\ne:\nf: 0x1F\ng: 0o17\nh: 1e3\ni: 18446744073709551615";
    assert_eq!(
        parse(text).unwrap(),
        json!({"a": 1, "b": -2.5, "c": true, "d": null, "e": null, "f": 31, "g": 15, "h": 1000.0, "i": u64::MAX})
    );
}

#[test]
fn text_that_only_resembles_another_type_stays_text() {
    let text =
        "a: 3.0.3\nb: 2026-01-02\nc: yes\nd: .inf\ne: '1'\nf: !!str 1\ng: \"true\"\nh: 1-2\ni: 0x";
    assert_eq!(
        parse(text).unwrap(),
        json!({"a": "3.0.3", "b": "2026-01-02", "c": "yes", "d": ".inf", "e": "1", "f": "1", "g": "true", "h": "1-2", "i": "0x"})
    );
}

#[test]
fn block_text_keeps_or_folds_its_lines() {
    let text = "kept: |\n  one\n  two\nfolded: >-\n  one\n  two\n";
    assert_eq!(
        parse(text).unwrap(),
        json!({"kept": "one\ntwo\n", "folded": "one two"})
    );
}

#[test]
fn unquoted_numeric_keys_keep_their_spelling() {
    assert_eq!(
        parse("200: ok\n0404: missing").unwrap(),
        json!({"200": "ok", "0404": "missing"})
    );
}

#[test]
fn aliases_repeat_and_merge_keys_fill_gaps() {
    let text = "base: &base {a: 1, b: 2}\nsame: *base\nmerged:\n  <<: *base\n  b: 3\nlist:\n  <<: [*base, {c: 4}]";
    assert_eq!(
        parse(text).unwrap(),
        json!({
            "base": {"a": 1, "b": 2},
            "same": {"a": 1, "b": 2},
            "merged": {"a": 1, "b": 3},
            "list": {"a": 1, "b": 2, "c": 4}
        })
    );
}

#[test]
fn a_quoted_merge_key_is_an_ordinary_key() {
    assert_eq!(parse("'<<': 1").unwrap(), json!({"<<": 1}));
}

#[test]
fn json_is_read_as_yaml() {
    let text = r#"{"a": [1, "x", null], "b": {"c": false}}"#;
    assert_eq!(
        parse(text).unwrap(),
        serde_json::from_str::<Value>(text).unwrap()
    );
}

#[test]
fn an_empty_document_is_null() {
    assert_eq!(parse("").unwrap(), Value::Null);
    assert_eq!(parse("# only a comment\n").unwrap(), Value::Null);
}

#[test]
fn an_empty_trailing_document_is_ignored() {
    assert_eq!(parse("a: 1\n---\n").unwrap(), json!({"a": 1}));
}

#[test]
fn mistakes_are_located() {
    assert_eq!(
        problem("a: 1\nb:\n  c: 1\n  c: 2"),
        (4, 3, "the key c is repeated".to_string())
    );
    assert_eq!(problem("a: 1\n---\nb: 2").0, 3);
    assert_eq!(problem("a: [1, 2\nb: 3").0, 2);
    assert!(parse("<<: 1")
        .unwrap_err()
        .to_string()
        .ends_with("at line 1 column 5"));
}

#[test]
fn hostile_documents_are_refused() {
    let bomb = (1..9).fold(
        "a0: &a0 [x,x,x,x,x,x,x,x,x,x]".to_string(),
        |text, level| {
            let previous = vec![format!("*a{}", level - 1); 10].join(",");
            format!("{text}\na{level}: &a{level} [{previous}]")
        },
    );
    assert!(problem(&bomb).2.contains("repeat too much"));
    let long_text = format!(
        "a: &a {}\nb: [{}]",
        "x".repeat(1_000_000),
        vec!["*a"; 100].join(",")
    );
    assert!(problem(&long_text).2.contains("repeat too much"));
    let nested_anchors: String = (0..100).map(|level| format!("&n{level} [")).collect();
    let numbers = vec!["1"; 20_000].join(",");
    let nested_anchors = format!("{nested_anchors}{numbers}{}", "]".repeat(100));
    assert!(problem(&nested_anchors).2.contains("repeat too much"));
    let deep = |inner: &str| format!("{}{inner}{}", "[".repeat(70), "]".repeat(70));
    let stacked_aliases = format!("a: &a {}\nb: {}", deep("1"), deep("*a"));
    assert!(problem(&stacked_aliases).2.contains("too deeply"));
    assert!(parse(&"[".repeat(100_000)).is_err());
    assert!(parse("a: &a [*a]").is_err());
    assert!(parse("? [a, b]\n: 1").is_err());
}
