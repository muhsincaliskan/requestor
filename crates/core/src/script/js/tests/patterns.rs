use std::time::Duration;

use super::{converted, lines, round_trip};
use crate::header::Header;
use crate::response::HttpResponse;
use crate::script::{Phase, Script, ScriptContext, ScriptReport};
use crate::variables::VariableScope;

const JSON: &str = "const r = pm.response.json();\n";

fn assertion(line: &str) -> String {
    converted(&format!("{JSON}pm.test(\"t\", () => {{ {line} }});"))
}

fn run(source: &str, body: &str) -> ScriptReport {
    let response = HttpResponse {
        status: 201,
        reason: String::new(),
        version: String::new(),
        headers: vec![Header::new("X-Id", "7")],
        body: body.as_bytes().to_vec(),
        truncated: false,
        elapsed: Duration::ZERO,
        timing: None,
    };
    Script::from_javascript(&lines(source), Phase::AfterResponse)
        .unwrap()
        .run(&ScriptContext {
            response: Some(&response),
            variables: &VariableScope::new(),
        })
}

#[test]
fn common_assertions_convert() {
    for (javascript, expected) in [
        (
            "pm.expect(pm.response.code).to.be.oneOf([200, 201]);",
            "status is 200 or status is 201",
        ),
        (
            "pm.expect([200, 201]).to.include(pm.response.code);",
            "status is 200 or status is 201",
        ),
        (
            "pm.expect(pm.response.code).to.not.be.oneOf([400, 500]);",
            "status is not 400 and status is not 500",
        ),
        ("pm.response.to.have.status('Created');", "status is 201"),
        ("pm.response.to.be.ok;", "status is 200"),
        (
            "pm.response.to.be.success;",
            "status at least 200 and status below 300",
        ),
        (
            "pm.response.to.have.header('X-Id', '7');",
            "header X-Id is \"7\"",
        ),
        (
            "pm.response.to.not.have.header('X-Old');",
            "header X-Old not exists",
        ),
        ("pm.response.to.be.json;", "json exists"),
        (
            "pm.response.to.have.jsonBody('data.id', 5);",
            "json data.id is 5",
        ),
        (
            "pm.expect(r.items).to.be.an('array').that.is.not.empty;",
            "json items is a list and json items is not empty",
        ),
        ("pm.expect(r.name).to.be.a('string');", "json name is text"),
        (
            "pm.expect(r.user).to.have.property('id');",
            "json user.id exists",
        ),
        ("pm.expect(r).to.have.property('id', 5);", "json id is 5"),
        (
            "pm.expect(r.items).to.have.lengthOf(3);",
            "count items is 3",
        ),
        (
            "pm.expect(r.items.length).to.be.at.least(1);",
            "count items at least 1",
        ),
        (
            "pm.expect(r.n).to.be.within(1, 9);",
            "json n at least 1 and json n at most 9",
        ),
        ("pm.expect(r.error).to.be.null;", "json error is null"),
        ("pm.expect(r.ok).to.be.true;", "json ok is true"),
        (
            "pm.expect(r.ok, 'must be ok').to.be.ok;",
            "json ok is truthy",
        ),
        (
            "pm.expect(Array.isArray(r.items)).to.be.true;",
            "json items is a list",
        ),
        ("pm.expect(r.a === 1).to.be.true;", "json a is 1"),
    ] {
        assert_eq!(
            assertion(javascript),
            format!("expect {expected} named \"t\""),
            "{javascript}"
        );
    }
}

#[test]
fn new_words_survive_a_trip_through_javascript() {
    round_trip("expect json items is a list\nexpect json a is not a list\nexpect json a is an object\nexpect json a is text\nexpect json a is not a number\nexpect json a is a boolean");
    round_trip("expect count items above 0\nexpect count is 2\nsave count items as total\nexpect json n at least 1\nexpect time at most 500 ms\nexpect json ok is truthy\nexpect header X-Id is not truthy");
    round_trip("if json items is a list and count items at least 1 and json ok is truthy and json e is null\n  set a to 1\nend\nif json items is not a list or json ok is not truthy or json e is not null\n  set b to 1\nend");
}

#[test]
fn a_false_value_fails_a_true_assertion() {
    let source = format!(
        "{JSON}pm.test(\"t\", () => {{ pm.expect(r.ok).to.be.true; }});\nif (r.ok) {{ pm.environment.set(\"a\", 1); }}"
    );
    let report = run(&source, r#"{"ok": false}"#);
    assert_eq!(report.passed_count(), 0);
    assert!(report.writes.is_empty());
}

#[test]
fn a_value_is_only_saved_when_the_assertions_before_it_pass() {
    let source = format!(
        "{JSON}pm.test(\"t\", () => {{\n  pm.response.to.have.status(201);\n  pm.expect(r.id).to.be.oneOf([1, 2]);\n  pm.environment.set(\"id\", r.id);\n  pm.expect(r.name).to.exist;\n}});"
    );
    let passing = run(&source, r#"{"id": 2, "name": "x"}"#);
    assert!(passing.all_passed());
    assert_eq!(passing.writes.len(), 1);
    let failing = run(&source, r#"{"id": 3, "name": "x"}"#);
    assert!(!failing.all_passed());
    assert!(failing.writes.is_empty());
}

#[test]
fn a_bare_assertion_stops_the_script_when_it_fails() {
    let source = "pm.expect(pm.response.code).to.eql(200);\npm.environment.set(\"a\", 1);";
    let report = run(source, "not json");
    assert_eq!(report.failure.as_deref(), Some("Status is 200"));
    assert!(report.writes.is_empty());
    let unreadable = run("pm.expect(pm.response.json().a).to.eql(1);", "not json");
    assert!(unreadable.failure.is_some());
}

#[test]
fn everyday_syntax_is_accepted() {
    let source = "/* checks\n * for users */\n'use strict';\nconst { id, name: label } = pm.response.json();\nconst expected = 5;\nconsole.log('user', id);\nif (200 === pm.response.code) pm.environment.set('id', id);\nelse if (id != null) { pm.environment.set('label', label); }\npm.test('t', async () => { pm.expect(id).to.eql(expected); });";
    assert_eq!(
        converted(source),
        "# checks\n# for users\n# console.log(…)\nif status is 200\n  save json id as id\nelse if json id exists and json id is not null\n  save json name as label\nend\nexpect json id is 5 named \"t\""
    );
}

#[test]
fn a_name_is_not_trusted_after_its_variable_changes() {
    let source = "const old = pm.environment.get('a');\npm.environment.set('a', '2');\nif (old === '1') { pm.environment.set('b', 1); }";
    assert!(Script::from_javascript(&lines(source), Phase::AfterResponse).is_err());
    let shadowed = format!(
        "{JSON}if (pm.response.code === 200) {{ const r = pm.response.json().data; }}\npm.environment.set('a', r.id);"
    );
    assert!(Script::from_javascript(&lines(&shadowed), Phase::AfterResponse).is_err());
}

#[test]
fn a_named_guard_condition_skips() {
    let source = "const allowed = pm.collectionVariables.get('allow') === 'true';\nif (!allowed) {\n  console.log('skipped');\n  pm.execution.skipRequest();\n}";
    let script = Script::from_javascript(&lines(source), Phase::BeforeRequest).unwrap();
    assert_eq!(
        script.text(),
        "if not {{allow}} in collection is \"true\"\n  # console.log(\"skipped\")\n  skip\nend"
    );
}

fn is_rejected(source: &str, phase: Phase) -> bool {
    Script::from_javascript(&lines(source), phase).is_err()
}

#[test]
fn patterns_without_an_exact_meaning_stay_unconverted() {
    for body in [
        "pm.expect(pm.environment.get('a')).to.be.a('number');",
        "pm.expect(pm.environment.get('a')).to.be.oneOf([1, 2]);",
        "pm.expect().to.be.true;",
        "pm.expect(r.a).to.unknownWord;",
    ] {
        let source = format!("{JSON}pm.test(\"t\", () => {{ {body} }});");
        assert!(is_rejected(&source, Phase::AfterResponse), "{body}");
    }
    let nested = "pm.test('a', () => { pm.test('b', () => { pm.expect(pm.response.code).to.eql(200); }); pm.environment.set('x', 1); });";
    assert!(is_rejected(nested, Phase::AfterResponse));
}

#[test]
fn guards_that_compare_a_variable_with_a_flag_stay_unconverted() {
    for condition in [
        "pm.environment.get('a') == true",
        "pm.environment.get('a') === null",
        "!pm.environment.get('a')",
        "pm.environment.get('a') === 1",
    ] {
        let source = format!("if ({condition}) {{ pm.execution.skipRequest(); }}");
        assert!(is_rejected(&source, Phase::BeforeRequest), "{condition}");
    }
}

#[test]
fn written_guards_survive_a_trip_through_javascript() {
    for text in [
        "if {{allow}} is not \"true\"\n  skip\nend",
        "if {{allow}} is not truthy\n  skip\nend",
        "if {{allow}} not exists\n  skip\nend",
    ] {
        let script = Script::parse(text, Phase::BeforeRequest).unwrap();
        let back = Script::from_javascript(&script.javascript_lines(), Phase::BeforeRequest);
        assert!(back.is_ok(), "{:?}", script.javascript_lines());
    }
}

#[test]
fn a_flag_guard_keeps_its_meaning_through_javascript() {
    let script = Script::parse(
        "if {{allow}} is not true\n  skip\nend",
        Phase::BeforeRequest,
    )
    .unwrap();
    let back = Script::from_javascript(&script.javascript_lines(), Phase::BeforeRequest).unwrap();
    assert_eq!(back.text(), "if {{allow}} is not \"true\"\n  skip\nend");
}

#[test]
fn a_missing_list_is_not_an_empty_one() {
    let source = format!("{JSON}if (!r.items.length) {{ pm.environment.set('none', '1'); }}");
    assert_eq!(run(&source, r#"{"items": []}"#).writes.len(), 1);
    assert!(run(&source, "{}").writes.is_empty());
    let negated =
        format!("{JSON}pm.test('t', () => {{ pm.expect(r.items).to.not.have.lengthOf(3); }});");
    assert!(run(&negated, r#"{"items": [1]}"#).all_passed());
    assert!(!run(&negated, "{}").all_passed());
}

#[test]
fn null_and_text_flags_do_not_pass_strict_assertions() {
    let exists = format!("{JSON}pm.test('t', () => {{ pm.expect(r.a).to.exist; }});");
    assert!(!run(&exists, r#"{"a": null}"#).all_passed());
    let is_true = format!("{JSON}pm.test('t', () => {{ pm.expect(r.a).to.be.true; }});");
    assert!(!run(&is_true, r#"{"a": "true"}"#).all_passed());
    assert!(run(&is_true, r#"{"a": true}"#).all_passed());
}

#[test]
fn a_field_named_length_is_not_a_count() {
    round_trip("expect json box.length is 5");
}

#[test]
fn a_comment_before_an_unbraced_body_keeps_the_guard() {
    let source =
        "if (pm.response.code === 200)\n  // only then\n  pm.environment.set('a', 1);\npm.environment.set('b', 2);";
    assert_eq!(
        converted(source),
        "if status is 200\n  # only then\n  set a to 1\nend\nset b to 2"
    );
}
