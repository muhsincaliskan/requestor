use std::ops::Range;

use eframe::egui::text::CCursor;
use eframe::egui::{
    vec2, CursorIcon, Event, Galley, Key, KeyboardShortcut, Modifiers, Pos2, Rect, Response, Ui,
};

use crate::response::{BodySelection, ResponseBuffer};

const SELECT_ALL: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::A);

pub(super) fn follow_pointer(
    ui: &Ui,
    response: &Response,
    selection: &mut BodySelection,
    offset_at: impl Fn(Pos2) -> usize,
) {
    if response.drag_started() || response.clicked() {
        ui.memory_mut(|memory| memory.stop_text_input());
    }
    if response.drag_started() {
        if let Some(press) = ui.input(|input| input.pointer.press_origin()) {
            selection.begin(offset_at(press));
        }
    } else if response.clicked() {
        selection.clear();
    }
    let pointer = ui.input(|input| input.pointer.latest_pos());
    if let Some(pos) = pointer.filter(|pos| response.rect.y_range().contains(pos.y)) {
        selection.extend(offset_at(pos));
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
}

pub(super) fn paint_selection(
    ui: &Ui,
    text: &Galley,
    origin: Pos2,
    columns: Range<usize>,
    height: f32,
) {
    let start = text.pos_from_cursor(CCursor::new(columns.start)).min.x;
    let end = text.pos_from_cursor(CCursor::new(columns.end)).min.x;
    let rect = Rect::from_min_max(origin + vec2(start, 0.0), origin + vec2(end, height));
    ui.painter()
        .rect_filled(rect, 0.0, ui.visuals().selection.bg_fill);
}

pub(super) fn scroll_while_dragging(
    ui: &Ui,
    row_height: f32,
    selection: &mut BodySelection,
    shown: Range<usize>,
) {
    let pointer = ui.input(|input| input.pointer.latest_pos());
    let (Some(pos), true) = (pointer, selection.is_dragging()) else {
        return;
    };
    let clip = ui.clip_rect();
    if pos.y < clip.top() {
        ui.scroll_with_delta(vec2(0.0, row_height));
        selection.extend(shown.start);
    } else if pos.y > clip.bottom() {
        ui.scroll_with_delta(vec2(0.0, -row_height));
        selection.extend(shown.end);
    } else {
        return;
    }
    ui.ctx().request_repaint();
}

pub(super) fn handle_keys(
    ui: &Ui,
    buffer: &ResponseBuffer,
    selection: &mut BodySelection,
    hovered: bool,
) {
    if !ui.input(|input| input.pointer.primary_down()) {
        selection.finish();
    }
    if ui.memory(|memory| memory.focused().is_some()) {
        return;
    }
    if hovered && ui.input_mut(|input| input.consume_shortcut(&SELECT_ALL)) {
        selection.select_all(buffer);
    }
    let copy = ui.input(|input| input.events.contains(&Event::Copy));
    if let Some(text) = selection.text(buffer).filter(|_| copy) {
        ui.ctx().copy_text(text.to_string());
    }
}
