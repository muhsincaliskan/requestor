use eframe::egui::text::CCursorRange;
use eframe::egui::{Context, Event, Id, Key, Modifiers, TextEdit};

use super::popup::place_cursor;

const LEVEL: &str = "  ";
const OPENERS: [char; 2] = ['{', '['];
const CLOSERS: [&str; 2] = ["}", "]"];

pub fn keep_on_enter(ctx: &Context, id: Id, text: &str) -> bool {
    let Some(selection) = selection(ctx, id) else {
        return false;
    };
    let start = selection.as_sorted_char_range().start.into();
    let indent = after_line_of(text, start);
    ctx.input_mut(|input| {
        let enter = input.events.iter_mut().find(|event| is_plain_enter(event));
        enter
            .map(|event| *event = Event::Paste(format!("\n{indent}")))
            .is_some()
    })
}

fn is_plain_enter(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Enter,
            pressed: true,
            modifiers: Modifiers::NONE,
            ..
        }
    )
}

pub fn step_back_on_closer(ctx: &Context, id: Id, text: &mut String) -> bool {
    let closes = ctx.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, Event::Text(typed) if CLOSERS.contains(&typed.as_str())))
    });
    let Some(selection) = selection(ctx, id).filter(|found| closes && found.is_empty()) else {
        return false;
    };
    let cursor: usize = selection.primary.index.into();
    let Some(shortened) = without_last_level(text, cursor) else {
        return false;
    };
    *text = shortened;
    place_cursor(ctx, id, cursor - LEVEL.len());
    true
}

fn selection(ctx: &Context, id: Id) -> Option<CCursorRange> {
    TextEdit::load_state(ctx, id)?.cursor.char_range()
}

fn after_line_of(text: &str, cursor: usize) -> String {
    let before = &text[..byte_index(text, cursor)];
    let line = before.rsplit('\n').next().unwrap_or_default();
    let indent = &line[..line.len() - line.trim_start().len()];
    if line.trim_end().ends_with(OPENERS) {
        format!("{indent}{LEVEL}")
    } else {
        indent.to_string()
    }
}

fn without_last_level(text: &str, cursor: usize) -> Option<String> {
    let end = byte_index(text, cursor);
    let line = text[..end].rsplit('\n').next().unwrap_or_default();
    let removable = line.ends_with(LEVEL) && line.trim().is_empty();
    removable.then(|| format!("{}{}", &text[..end - LEVEL.len()], &text[end..]))
}

fn byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::{after_line_of, without_last_level};

    #[test]
    fn a_new_line_keeps_the_indentation_and_opens_a_level() {
        assert_eq!(after_line_of("  \"a\": 1,", 9), "  ");
        assert_eq!(after_line_of("  \"a\": {", 8), "    ");
        assert_eq!(after_line_of("[", 1), "  ");
        assert_eq!(after_line_of("plain", 5), "");
        assert_eq!(after_line_of("  ş: [\nnext", 6), "    ");
    }

    #[test]
    fn a_closer_steps_back_only_on_a_blank_line() {
        assert_eq!(without_last_level("{\n    ", 6).unwrap(), "{\n  ");
        assert_eq!(without_last_level("{\n  \"a\"  ", 9), None);
        assert_eq!(without_last_level("{\n", 2), None);
    }
}
