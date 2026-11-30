use std::fs;
use std::path::Path;

const BUTTON_CALLS: [&str; 4] = [
    "button(",
    "Button::new(",
    "menu_button(",
    "Button::selectable(",
];
const CONST_PREFIX: &str = "const ";
const STR_TYPE: &str = ": &str = \"";
const SOURCE_EXTENSION: &str = "rs";

fn is_glyph(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| !character.is_alphanumeric() && !character.is_whitespace())
}

fn glyph_constants(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix(CONST_PREFIX))
        .filter_map(|rest| rest.split_once(STR_TYPE))
        .filter(|(_, value)| value.strip_suffix("\";").is_some_and(is_glyph))
        .map(|(name, _)| name)
        .collect()
}

fn glyph_buttons(source: &str) -> Vec<String> {
    let constants = glyph_constants(source);
    BUTTON_CALLS
        .iter()
        .flat_map(|call| {
            source
                .match_indices(call)
                .map(move |(at, _)| &source[at + call.len()..])
        })
        .filter_map(|argument| {
            let argument = argument.trim_start();
            let literal = argument
                .strip_prefix('"')
                .and_then(|rest| rest.split_once('"'))
                .map(|(text, _)| text)
                .filter(|text| is_glyph(text));
            let constant = constants.iter().find(|name| {
                argument.starts_with(*name)
                    && !argument[name.len()..]
                        .starts_with(|next: char| next == '_' || next.is_alphanumeric())
            });
            literal.or(constant.copied()).map(str::to_string)
        })
        .collect()
}

fn scan(directory: &Path, offenders: &mut Vec<String>) {
    for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan(&path, offenders);
        } else if path
            .extension()
            .is_some_and(|extension| extension == SOURCE_EXTENSION)
        {
            let source = fs::read_to_string(&path).unwrap_or_default();
            offenders.extend(
                glyph_buttons(&source)
                    .into_iter()
                    .map(|glyph| format!("{}: {glyph}", path.display())),
            );
        }
    }
}

#[test]
fn buttons_use_drawn_icons_instead_of_glyph_text() {
    let mut offenders = Vec::new();
    scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut offenders,
    );
    assert!(
        offenders.is_empty(),
        "use widgets::Icon for these buttons: {offenders:#?}"
    );
}

#[test]
fn the_guard_spots_glyph_labels_and_ignores_words() {
    let source = "const NEW_LABEL: &str = \"+\";\nconst SAVE_LABEL: &str = \"Save\";\n\
                  ui.button(NEW_LABEL);\nui.button(SAVE_LABEL);\nui.add(Button::new(\"×\"));\n\
                  ui.button(NEW_LABEL_TEXT);";
    assert_eq!(glyph_buttons(source), ["NEW_LABEL", "×"]);
}
