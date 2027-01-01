use super::DocumentReview;

const PETS: &str = include_str!("../../../../tests/fixtures/petstore_openapi.yaml");

fn problems(text: &str) -> Vec<(usize, String)> {
    DocumentReview::of(text)
        .problems
        .into_iter()
        .map(|problem| (problem.place.line, problem.message))
        .collect()
}

const HEADER: &str = "openapi: 3.0.3\ninfo: {title: Shop, version: 1}\npaths:\n";

#[test]
fn a_sound_document_has_an_outline_and_no_problems() {
    let text = format!(
        "{HEADER}  /b/{{id}}:\n    parameters:\n      - {{name: id, in: path}}\n    get:\n      tags: [shop]\n      summary: Read\n      responses: {{200: {{description: ok}}}}\n  /a:\n    post:\n      responses: {{}}\n"
    );
    let review = DocumentReview::of(&text);
    assert_eq!(review.problems, []);
    let outline = review.outline.unwrap();
    assert_eq!(
        (outline.title.as_str(), outline.version.as_str()),
        ("Shop", "1")
    );
    let shown: Vec<(&str, &str, &str, usize)> = outline
        .operations
        .iter()
        .map(|operation| {
            (
                operation.method.as_str(),
                operation.path.as_str(),
                operation.name.as_str(),
                operation.line,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [("GET", "/b/{id}", "Read", 7), ("POST", "/a", "POST /a", 12)]
    );
    assert_eq!(outline.operations[0].folder.as_deref(), Some("shop"));
}

#[test]
fn syntax_mistakes_stop_the_review_at_their_line() {
    let review = DocumentReview::of("openapi: 3.0.0\ninfo:\n  title: a\n  title: b");
    assert!(review.outline.is_none());
    assert_eq!(review.problems[0].place.line, 4);
    assert_eq!(problems("{\n  \"openapi\": \"3.0.0\",\n}")[0].0, 3);
}

#[test]
fn missing_basics_are_named() {
    let found = problems("openapi: 3.1.0\ninfo:\n  title: x\n");
    assert_eq!(
        found,
        [
            (1, "paths is missing".to_string()),
            (2, "info.version is missing".to_string())
        ]
    );
    assert!(problems("swagger: '2.0'")[0].1.contains("Swagger 2.0"));
    assert!(problems("").is_empty());
}

#[test]
fn operations_are_checked_against_their_path_and_each_other() {
    let text = format!(
        "{HEADER}  /a/{{id}}:\n    get:\n      operationId: read\n      responses: {{}}\n  /b:\n    get:\n      operationId: read\n      parameters:\n        - {{name: id, in: path}}\n  c: {{}}\n"
    );
    assert_eq!(
        problems(&text),
        [
            (5, "the path parameter {id} is not described".to_string()),
            (9, "GET /b has no responses".to_string()),
            (9, "the path parameter id is not part of /b".to_string()),
            (
                10,
                "operationId read is already used by GET /a/{id}".to_string()
            ),
            (13, "the path c must start with /".to_string()),
        ]
    );
}

#[test]
fn broken_local_references_are_found_where_they_are_written() {
    let text = format!(
        "{HEADER}  /a:\n    get:\n      responses:\n        200:\n          $ref: '#/components/responses/Ok'\n          example: {{$ref: '#/nope'}}\n"
    );
    assert_eq!(
        problems(&text),
        [(8, "#/components/responses/Ok does not exist".to_string())]
    );
}

#[test]
fn an_unresolvable_parameter_reference_is_reported_once() {
    let text = format!(
        "{HEADER}  /a/{{id}}:\n    get:\n      parameters: [{{$ref: '#/components/parameters/Id'}}]\n      responses: {{}}\n"
    );
    assert_eq!(problems(&text).len(), 1);
}

#[test]
fn json_character_escapes_do_not_hide_later_lines() {
    let text = "{\n\"openapi\": \"3.1.0\",\n\"info\": {\"title\": \"\\ud83d\\ude00 \\\\u\", \"version\": \"1\"},\n\"paths\": {\n\"a\": {}}}";
    assert_eq!(
        problems(text),
        [(5, "the path a must start with /".to_string())]
    );
}

#[test]
fn json_and_yaml_give_the_same_outline() {
    let json = include_str!("../../../../tests/fixtures/petstore_openapi.json");
    let names = |text: &str| {
        let outline = DocumentReview::of(text).outline.unwrap();
        outline
            .operations
            .into_iter()
            .map(|operation| operation.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(PETS), names(json));
}
