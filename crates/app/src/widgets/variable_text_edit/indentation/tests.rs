use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{Context, Event, Id, Key, Modifiers, RawInput};

use super::{
    after_line_of, shift_on_tab, with_lines_moved, without_last_level, LEVEL, OPENERS, YAML_OPENERS,
};

#[test]
fn a_new_line_keeps_the_indentation_and_opens_a_level() {
    assert_eq!(after_line_of("  \"a\": 1,", 9, &OPENERS), "  ");
    assert_eq!(after_line_of("  \"a\": {", 8, &OPENERS), "    ");
    assert_eq!(after_line_of("[", 1, &OPENERS), "  ");
    assert_eq!(after_line_of("plain", 5, &OPENERS), "");
    assert_eq!(after_line_of("  ş: [\nnext", 6, &OPENERS), "    ");
}

#[test]
fn a_yaml_key_without_a_value_opens_a_level() {
    assert_eq!(after_line_of("  get:", 6, &YAML_OPENERS), "    ");
    assert_eq!(after_line_of("  title: x", 10, &YAML_OPENERS), "  ");
}

fn outdented(line: &str) -> Option<String> {
    line.strip_prefix(LEVEL).map(str::to_string)
}

#[test]
fn only_the_chosen_lines_move_and_stay_chosen() {
    let indent = |line: &str| Some(format!("{LEVEL}{line}"));
    let text = "ş:\n  b: 1\n  c: 2\nd";
    assert_eq!(
        with_lines_moved(text, 5..12, indent),
        ("ş:\n    b: 1\n    c: 2\nd".to_string(), 7..16)
    );
    assert_eq!(
        with_lines_moved(text, 5..12, outdented),
        ("ş:\nb: 1\nc: 2\nd".to_string(), 3..8)
    );
}

#[test]
fn a_line_without_a_level_is_left_alone() {
    for cursor in 0..=4 {
        let (text, chosen) = with_lines_moved("a: 1", cursor..cursor, outdented);
        assert_eq!((text.as_str(), chosen), ("a: 1", cursor..cursor));
    }
    assert_eq!(
        with_lines_moved("    a", 5..5, outdented),
        ("  a".to_string(), 3..3)
    );
}

#[test]
fn a_closer_steps_back_only_on_a_blank_line() {
    assert_eq!(without_last_level("{\n    ", 6).unwrap(), "{\n  ");
    assert_eq!(without_last_level("{\n  \"a\"  ", 9), None);
    assert_eq!(without_last_level("{\n", 2), None);
}

fn after_tab(text: &str, modifiers: Modifiers) -> String {
    let ctx = Context::default();
    let id = Id::new("text");
    let mut text = text.to_string();
    let mut state = TextEditState::default();
    let whole = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
    state.cursor.set_char_range(Some(whole));
    state.store(&ctx, id);
    let input = RawInput {
        events: vec![Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..RawInput::default()
    };
    ctx.memory_mut(|memory| memory.request_focus(id));
    let mut output = ctx.run_ui(input, |ui| {
        assert!(shift_on_tab(ui.ctx(), id, &mut text));
    });
    output.textures_delta.clear();
    text
}

#[test]
fn tab_moves_the_chosen_lines_in_and_shift_tab_moves_them_back() {
    assert_eq!(after_tab("  a:\n  b:", Modifiers::NONE), "    a:\n    b:");
    assert_eq!(after_tab("  a:\n  b:", Modifiers::SHIFT), "a:\nb:");
}
