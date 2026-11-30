use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    vec2, Color32, CursorIcon, FontId, Galley, Rect, ScrollArea, Sense, TextFormat, TextStyle, Ui,
};
use requestor_core::response::ResponseFormat;

use super::body::digits;
use super::row_menu;
use super::row_selection::{follow_pointer, handle_keys, paint_selection, scroll_while_dragging};
use crate::response::{BodyDisplay, BodyFolds, BodySearch, BodySelection, ResponseBuffer};
use crate::widgets::{append_row, SyntaxPalette};

const SCROLL_ID: &str = "response-body";
const GUTTER_GAP: &str = " ";
const FOLDED_MARK: &str = "▸";
const UNFOLDED_MARK: &str = "▾";
const NO_MARK: &str = " ";
const FOLDED_GAP: &str = " … ";
const ROWS_ABOVE_MATCH: f32 = 3.0;

struct RowStyle {
    format: ResponseFormat,
    font: FontId,
    height: f32,
    palette: SyntaxPalette,
    gutter_digits: usize,
    gutter_color: Color32,
    text_color: Color32,
}

struct LaidRow {
    gutter: Arc<Galley>,
    text: Arc<Galley>,
}

struct BodyRows<'a> {
    buffer: &'a ResponseBuffer,
    search: &'a BodySearch,
    selection: &'a mut BodySelection,
    folds: &'a mut BodyFolds,
}

impl RowStyle {
    fn new(ui: &Ui, buffer: &ResponseBuffer, format: ResponseFormat) -> Self {
        let visuals = ui.visuals();
        RowStyle {
            format,
            font: TextStyle::Monospace.resolve(ui.style()),
            height: ui.text_style_height(&TextStyle::Monospace),
            palette: SyntaxPalette::for_mode(visuals.dark_mode),
            gutter_digits: digits(buffer.row_count()),
            gutter_color: visuals.weak_text_color(),
            text_color: visuals.text_color(),
        }
    }

    fn lay_out(&self, ui: &Ui, rows: &BodyRows<'_>, index: usize) -> LaidRow {
        let width = self.gutter_digits;
        let mark = match (rows.folds.closing_of(index), rows.folds.is_folded(index)) {
            (None, _) => NO_MARK,
            (Some(_), true) => FOLDED_MARK,
            (Some(_), false) => UNFOLDED_MARK,
        };
        let gutter = LayoutJob::simple_singleline(
            format!("{:>width$}{GUTTER_GAP}{mark}{GUTTER_GAP}", index + 1),
            self.font.clone(),
            self.gutter_color,
        );
        let mut text = LayoutJob::default();
        let buffer = rows.buffer;
        append_row(
            &mut text,
            buffer.row(index),
            self.format,
            &self.palette,
            &self.font,
        );
        if let Some(close) = rows
            .folds
            .closing_of(index)
            .filter(|_| rows.folds.is_folded(index))
        {
            let hidden = TextFormat::simple(self.font.clone(), self.gutter_color);
            text.append(FOLDED_GAP, 0.0, hidden);
            append_row(
                &mut text,
                buffer.row(close).trim_start(),
                self.format,
                &self.palette,
                &self.font,
            );
        }
        LaidRow {
            gutter: ui.painter().layout_job(gutter),
            text: ui.painter().layout_job(text),
        }
    }
}

pub(super) fn show(ui: &mut Ui, display: BodyDisplay<'_>, format: ResponseFormat) {
    let BodyDisplay {
        buffer,
        search,
        selection,
        folds,
    } = display;
    let style = RowStyle::new(ui, buffer, format);
    let mut area = ScrollArea::both().id_salt(SCROLL_ID).auto_shrink(false);
    if let Some(target) = search.take_scroll_target() {
        folds.reveal(target);
        let spaced = style.height + ui.spacing().item_spacing.y;
        let position = folds.position_of(target) as f32;
        area = area.vertical_scroll_offset((position - ROWS_ABOVE_MATCH).max(0.0) * spaced);
    }
    let mut rows = BodyRows {
        buffer,
        search,
        selection,
        folds,
    };
    let count = rows.folds.visible_count();
    let output = area.show_rows(ui, style.height, count, |ui, positions| {
        let Some(last) = positions.clone().last() else {
            return;
        };
        let shown = buffer.row_span(rows.folds.row_at(positions.start)).start
            ..buffer.row_span(rows.folds.row_at(last)).end;
        let indices: Vec<usize> = positions
            .map(|position| rows.folds.row_at(position))
            .collect();
        for index in indices {
            show_row(ui, &style, &mut rows, index);
        }
        scroll_while_dragging(ui, style.height, rows.selection, shown);
    });
    let hovered = ui.rect_contains_pointer(output.inner_rect);
    handle_keys(ui, buffer, rows.selection, hovered);
}

fn show_row(ui: &mut Ui, style: &RowStyle, rows: &mut BodyRows<'_>, index: usize) {
    if rows.search.is_match(index) {
        mark_row(ui, style.height, rows.search.current_row() == Some(index));
    }
    let row = style.lay_out(ui, rows, index);
    let gutter_width = row.gutter.size().x;
    let content = gutter_width + row.text.size().x;
    let size = vec2(content.max(ui.available_width()), style.height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let origin = rect.min + vec2(gutter_width, 0.0);
    if let Some(columns) = rows.selection.columns_in_row(rows.buffer, index) {
        paint_selection(ui, &row.text, origin, columns, style.height);
    }
    ui.painter()
        .galley(rect.min, Arc::clone(&row.gutter), style.text_color);
    ui.painter()
        .galley(origin, Arc::clone(&row.text), style.text_color);
    let closing = rows.folds.closing_of(index);
    row_menu::attach(&response, rows.buffer, index, closing);
    let foldable = closing.is_some();
    let on_gutter = response
        .interact_pointer_pos()
        .or(response.hover_pos())
        .is_some_and(|pos| pos.x < origin.x);
    if foldable && on_gutter {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if response.clicked() {
            rows.folds.toggle(index);
        }
        return;
    }
    let buffer = rows.buffer;
    let offset_at = |pos| buffer.offset_at(index, row.text.cursor_from_pos(pos - origin).index.0);
    let word_at = |offset| buffer.word_around(index, offset);
    follow_pointer(ui, &response, rows.selection, offset_at, word_at);
}

fn mark_row(ui: &Ui, row_height: f32, current: bool) {
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), row_height));
    let visuals = ui.visuals();
    let fill = if current {
        visuals.selection.bg_fill
    } else {
        visuals.faint_bg_color
    };
    ui.painter().rect_filled(rect, 0.0, fill);
}
