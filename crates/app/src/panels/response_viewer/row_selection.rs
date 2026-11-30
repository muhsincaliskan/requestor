use std::ops::Range;

use eframe::egui::text::CCursor;
use eframe::egui::{
    vec2, CursorIcon, Event, Galley, Key, KeyboardShortcut, Modifiers, Pos2, Rangef, Rect,
    Response, Ui, Vec2,
};

use crate::response::{BodySelection, ResponseBuffer};

const SELECT_ALL: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::A);

pub(super) fn follow_pointer(
    ui: &Ui,
    response: &Response,
    selection: &mut BodySelection,
    offset_at: impl Fn(Pos2) -> usize,
    word_at: impl Fn(usize) -> Range<usize>,
) {
    if response.drag_started() || response.clicked() {
        ui.memory_mut(|memory| memory.stop_text_input());
    }
    if response.drag_started() {
        if let Some(press) = ui.input(|input| input.pointer.press_origin()) {
            selection.begin(offset_at(press));
        }
    } else if response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            selection.select(word_at(offset_at(pos)));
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
    step: f32,
    selection: &mut BodySelection,
    shown: Range<usize>,
) {
    let pointer = ui.input(|input| input.pointer.latest_pos());
    let (Some(pos), true) = (pointer, selection.is_dragging()) else {
        return;
    };
    let clip = ui.clip_rect();
    let delta = vec2(
        edge_push(pos.x, clip.x_range(), step),
        edge_push(pos.y, clip.y_range(), step),
    );
    if delta == Vec2::ZERO {
        return;
    }
    if delta.y > 0.0 {
        selection.extend(shown.start);
    } else if delta.y < 0.0 {
        selection.extend(shown.end);
    }
    ui.scroll_with_delta(delta);
    ui.ctx().request_repaint();
}

fn edge_push(position: f32, visible: Rangef, step: f32) -> f32 {
    if position < visible.min {
        step
    } else if position > visible.max {
        -step
    } else {
        0.0
    }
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
