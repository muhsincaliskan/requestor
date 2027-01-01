use std::ops::Range;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{Context, Event, Id, Key, Modifiers, TextEdit};

use super::popup::place_cursor;

const LEVEL: &str = "  ";
const OPENERS: [char; 2] = ['{', '['];
pub const YAML_OPENERS: [char; 3] = [':', '{', '['];
const CLOSERS: [&str; 2] = ["}", "]"];

pub fn keep_on_enter(ctx: &Context, id: Id, text: &str) -> bool {
    keep_on_enter_after(ctx, id, text, &OPENERS)
}

pub fn keep_on_enter_after(ctx: &Context, id: Id, text: &str, openers: &[char]) -> bool {
    if ctx.memory(|memory| !memory.has_focus(id)) {
        return false;
    }
    let Some(selection) = selection(ctx, id) else {
        return false;
    };
    let start = selection.as_sorted_char_range().start.into();
    let indent = after_line_of(text, start, openers);
    ctx.input_mut(|input| {
        let enter = input.events.iter_mut().find(|event| is_plain_enter(event));
        enter
            .map(|event| *event = Event::Paste(format!("\n{indent}")))
            .is_some()
    })
}

pub fn shift_on_tab(ctx: &Context, id: Id, text: &mut String) -> bool {
    if ctx.memory(|memory| !memory.has_focus(id)) {
        return false;
    }
    let Some(mut state) = TextEdit::load_state(ctx, id) else {
        return false;
    };
    let Some(selection) = state.cursor.char_range() else {
        return false;
    };
    let (steps_back, indents) = ctx.input_mut(|input| {
        (
            input.consume_key(Modifiers::SHIFT, Key::Tab),
            input.consume_key(Modifiers::NONE, Key::Tab),
        )
    });
    if !indents && !steps_back {
        return false;
    }
    let chosen = selection.as_sorted_char_range();
    let chosen = chosen.start.into()..chosen.end.into();
    let (shifted, moved) = if steps_back {
        with_lines_moved(text, chosen, |line| {
            line.strip_prefix(LEVEL).map(str::to_string)
        })
    } else if chosen.is_empty() {
        with_level_inserted(text, chosen.start)
    } else {
        with_lines_moved(text, chosen, |line| {
            (!line.trim().is_empty()).then(|| format!("{LEVEL}{line}"))
        })
    };
    *text = shifted;
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(moved.start),
        CCursor::new(moved.end),
    )));
    state.store(ctx, id);
    true
}

fn with_level_inserted(text: &str, cursor: usize) -> (String, Range<usize>) {
    let (before, after) = text.split_at(byte_index(text, cursor));
    let cursor = cursor + LEVEL.len();
    (format!("{before}{LEVEL}{after}"), cursor..cursor)
}

fn with_lines_moved(
    text: &str,
    chosen: Range<usize>,
    change: impl Fn(&str) -> Option<String>,
) -> (String, Range<usize>) {
    let mut moved = String::with_capacity(text.len());
    let mut edges = [chosen.start, chosen.end].map(|old| MovedEdge { old, new: None });
    let (mut line_start, mut moved_line_start) = (0, 0);
    for line in text.split_inclusive('\n') {
        let length = line.chars().count();
        let line_end = line_start + length;
        let last_position = line_end - usize::from(line.ends_with('\n'));
        let is_chosen = (line_start..=last_position).contains(&chosen.start)
            || (line_start > chosen.start && line_start < chosen.end);
        let changed = change(line).filter(|_| is_chosen);
        let line = changed.as_deref().unwrap_or(line);
        let moved_length = line.chars().count();
        for edge in &mut edges {
            if (line_start..=last_position).contains(&edge.old) {
                let column = column_after_move(edge.old - line_start, length, moved_length);
                edge.new = Some(moved_line_start + column);
            }
        }
        moved.push_str(line);
        line_start = line_end;
        moved_line_start += moved_length;
    }
    let [start, end] = edges.map(|edge| edge.new.unwrap_or(moved_line_start));
    (moved, start..end)
}

struct MovedEdge {
    old: usize,
    new: Option<usize>,
}

fn column_after_move(column: usize, length: usize, moved_length: usize) -> usize {
    if column == 0 {
        0
    } else {
        (column + moved_length).saturating_sub(length)
    }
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

fn after_line_of(text: &str, cursor: usize, openers: &[char]) -> String {
    let before = &text[..byte_index(text, cursor)];
    let line = before.rsplit('\n').next().unwrap_or_default();
    let indent = &line[..line.len() - line.trim_start().len()];
    if line.trim_end().ends_with(openers) {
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
mod tests;
