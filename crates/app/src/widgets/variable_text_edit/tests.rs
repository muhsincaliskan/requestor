use eframe::egui::{vec2, Context, Event, Id, Key, Modifiers, RawInput, Rect};
use requestor_core::variables::VariableScope;

use super::popup::place_cursor;
use super::{VariableHints, VariableTextEdit};

fn typed_at_end(start: &str, frames: Vec<Vec<Event>>) -> String {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let hints = VariableHints::new(VariableScope::default(), true);
    let id = Id::new("editor");
    let mut text = start.to_string();
    ctx.memory_mut(|memory| memory.request_focus(id));
    place_cursor(&ctx, id, start.chars().count());
    for events in std::iter::once(Vec::new()).chain(frames) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Default::default(), vec2(600.0, 400.0))),
            events,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            VariableTextEdit::new(&mut text, &hints)
                .multiline(4)
                .id(id)
                .show(ui);
        });
        output.textures_delta.clear();
    }
    text
}

fn enter() -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn enter_and_a_closing_brace_follow_the_structure() {
    let frames = vec![
        vec![enter(), Event::Text("1".into())],
        vec![enter()],
        vec![Event::Text("]".into())],
    ];
    assert_eq!(typed_at_end("  [", frames), "  [\n    1\n  ]");
}

#[test]
fn enter_and_a_closing_brace_in_one_frame_leave_the_line_above_alone() {
    let frames = vec![vec![enter(), Event::Text("}".into())]];
    assert_eq!(typed_at_end("    ", frames), "    \n    }");
}

#[test]
fn enter_without_indentation_adds_one_line() {
    assert_eq!(typed_at_end("plain", vec![vec![enter()]]), "plain\n");
}
