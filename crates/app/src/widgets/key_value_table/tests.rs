use eframe::egui::{vec2, Context, RawInput, Rect};
use requestor_core::draft::KeyValueRow;
use requestor_core::variables::VariableScope;
use requestor_core::workspace::InterfaceSettings;

use super::cells::value_cell;
use crate::theme::Look;
use crate::widgets::variable_text_edit::VariableHints;

const SCREEN: (f32, f32) = (900.0, 200.0);
const CELL_WIDTH: f32 = 400.0;
const WIDTH_TOLERANCE: f32 = 0.5;

fn cell_width(is_file: bool) -> f32 {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    Look::of(&InterfaceSettings::default()).apply(&ctx);
    let hints = VariableHints::new(VariableScope::default(), false);
    let mut row = KeyValueRow::new("key", "value");
    row.is_file = is_file;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            Default::default(),
            vec2(SCREEN.0, SCREEN.1),
        )),
        ..RawInput::default()
    };
    let mut width = 0.0;
    let mut output = ctx.run_ui(input, |ui| {
        width = ui
            .scope(|ui| value_cell(ui, &mut row, CELL_WIDTH, true, &hints, "cell".into()))
            .response
            .rect
            .width();
    });
    output.textures_delta.clear();
    width
}

#[test]
fn text_and_file_rows_line_up() {
    assert!((cell_width(true) - CELL_WIDTH).abs() <= WIDTH_TOLERANCE);
    assert!((cell_width(false) - CELL_WIDTH).abs() <= WIDTH_TOLERANCE);
}
