use crate::collection::Collection;
use crate::script::{Phase, ScriptChain, ScriptContext, ScriptOwner, UnconvertedGuards, Verdict};
use crate::variables::VariableScope;

const SKIP: &str = "pm.execution.skipRequest();";

fn chain(collection: &str, folder: &str, request: &str) -> ScriptChain {
    let event = |line: &str| serde_json::json!([{"listen": "prerequest", "script": {"exec": line.split('\n').collect::<Vec<_>>()}}]);
    let document = serde_json::json!({
        "info": {"name": "Shop"},
        "event": event(collection),
        "item": [{"name": "Consents", "event": event(folder), "item": [
            {"name": "Update", "event": event(request), "request": "http://h/"}
        ]}]
    });
    let collection = Collection::from_json(&document.to_string()).unwrap();
    collection.runnable_requests().remove(0).scripts
}

fn verdict(chain: &ScriptChain, guards: UnconvertedGuards) -> Verdict {
    let scope = VariableScope::new();
    chain
        .run_before(guards, |script, _| {
            script.run(&ScriptContext {
                response: None,
                variables: &scope,
            })
        })
        .verdict
}

fn shop() -> ScriptOwner {
    ScriptOwner::Collection("Shop".to_string())
}

#[test]
fn skip_request_is_honoured_at_every_level() {
    let folder = ScriptOwner::Folder("Consents".to_string());
    for (scripts, owner) in [
        (chain(SKIP, "", ""), shop()),
        (chain("", SKIP, ""), folder),
        (chain("", "", SKIP), ScriptOwner::Request),
    ] {
        assert_eq!(
            verdict(&scripts, UnconvertedGuards::Hold),
            Verdict::Skipped(owner)
        );
    }
    assert_eq!(
        verdict(&chain("", "", ""), UnconvertedGuards::Hold),
        Verdict::Send
    );
}

#[test]
fn an_unconverted_script_that_could_stop_the_request_holds_it() {
    for guard in [
        "await check(() => pm.execution.skipRequest());",
        "if (!CryptoJS) { throw new TypeError('no'); }",
        "[1].forEach(() => pm.expect.fail('no'));",
        "console.log(run(() => pm.execution.skipRequest()));",
        "pm.test('x', () => { pm.execution.skipRequest(); });",
        "pm.expect(pm.environment.get('env')).to.eql('dev');",
        "if (pm.environment.get('allow') !== true) { pm.execution.skipRequest(); }",
        "if (pm.environment.get('allow') === null) { pm.execution.skipRequest(); }",
    ] {
        let scripts = chain(guard, "", "");
        assert!(
            matches!(
                verdict(&scripts, UnconvertedGuards::Hold),
                Verdict::Held(held) if held[0].owner == shop()
            ),
            "{guard}"
        );
        assert_eq!(verdict(&scripts, UnconvertedGuards::Ignore), Verdict::Send);
    }
}

#[test]
fn an_unconverted_script_without_a_guard_only_warns() {
    let scripts = chain("pm.sendRequest('http://h/token');", "", "");
    assert_eq!(verdict(&scripts, UnconvertedGuards::Hold), Verdict::Send);
    assert_eq!(scripts.unconverted(Phase::BeforeRequest).count(), 1);
}

#[test]
fn a_skip_wins_over_a_later_unconverted_guard() {
    let scripts = chain(SKIP, "throw 1;", "");
    assert_eq!(
        verdict(&scripts, UnconvertedGuards::Hold),
        Verdict::Skipped(shop())
    );
}

#[test]
fn a_turned_off_guard_does_not_hold_the_request() {
    let document = format!(
        r#"{{"info":{{"name":"c"}},"item":[{{"name":"r","request":"http://h/","event":[
            {{"listen":"prerequest","disabled":true,"script":{{"exec":["{SKIP}"]}}}}]}}]}}"#
    );
    let collection = Collection::from_json(&document).unwrap();
    let scripts = collection.runnable_requests().remove(0).scripts;
    assert_eq!(verdict(&scripts, UnconvertedGuards::Hold), Verdict::Send);
}

#[test]
fn an_unconverted_script_holds_when_a_later_guard_may_depend_on_it() {
    let guard = "if (pm.variables.get('allow') == 'no') { pm.execution.skipRequest(); }";
    let scripts = chain("pm.sendRequest('http://h/allow');", "", guard);
    assert!(matches!(
        verdict(&scripts, UnconvertedGuards::Hold),
        Verdict::Held(held) if held.len() == 1
    ));
}

#[test]
fn every_held_script_is_named() {
    let guard = "check(() => pm.execution.skipRequest());";
    let held = verdict(&chain(guard, "", guard), UnconvertedGuards::Hold);
    let reason = held.reason().unwrap();
    assert!(reason.contains("of collection \"Shop\" (lines: 1), before request script (lines: 1)"));
}

#[test]
fn a_missing_value_skips_when_compared_with_null() {
    let guard = "if (pm.environment.get('token') == null) { pm.execution.skipRequest(); }";
    assert_eq!(
        verdict(&chain("", "", guard), UnconvertedGuards::Hold),
        Verdict::Skipped(ScriptOwner::Request)
    );
}
