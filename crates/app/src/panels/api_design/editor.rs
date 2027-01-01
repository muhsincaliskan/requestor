use std::sync::Arc;

use eframe::egui::cache::{ComputerMut, FrameCache};
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use eframe::egui::text_edit::{TextEditOutput, TextEditState};
use eframe::egui::util::undoer::{Settings, Undoer};
use eframe::egui::{
    pos2, vec2, Align, Align2, Context, FontId, Frame, Galley, Id, Margin, Rect, ScrollArea,
    TextBuffer, TextEdit, TextStyle, Ui, Vec2,
};
use requestor_core::import::openapi::review::is_json;
use requestor_core::response::ResponseFormat;

use crate::state::{Action, ApiDesign, DesignAction};
use crate::widgets::variable_text_edit::indentation::{
    keep_on_enter_after, shift_on_tab, YAML_OPENERS,
};
use crate::widgets::{append_row, append_yaml_row, SyntaxPalette};

const EDITOR_ID: &str = "api-design-editor";
const SCROLL_SALT: &str = "api-design-editor-scroll";
const GUTTER_WIDTH: i8 = 48;
const GUTTER_PADDING: f32 = 10.0;
const TEXT_MARGIN: i8 = 6;
const UNDO_BYTES: usize = 4 * 1024 * 1024;
const EXPECTED_BYTES: usize = 64 * 1024;
const MIN_UNDOS: usize = 8;
const MAX_UNDOS: usize = 100;

pub fn show(ui: &mut Ui, design: &mut ApiDesign, actions: &mut Vec<Action>) {
    let id = Id::new(EDITOR_ID);
    if std::mem::take(&mut design.is_freshly_opened) {
        start_history(ui.ctx(), id, design.text.len());
    }
    let revealed = design.revealed_line.take();
    if let Some(line) = revealed {
        place_cursor_on(ui.ctx(), id, &design.text, line);
    }
    let shifted = shift_on_tab(ui.ctx(), id, &mut design.text);
    keep_on_enter_after(ui.ctx(), id, &design.text, &YAML_OPENERS);
    let view = ui.available_rect_before_wrap();
    let edited = ScrollArea::both()
        .id_salt(SCROLL_SALT)
        .auto_shrink(false)
        .show(ui, |ui| {
            let output = text_edit(ui, id, &mut design.text, view.size());
            if revealed.is_some() {
                reveal_cursor(ui, &output);
            }
            line_numbers(ui, &output, view);
            output.response.changed()
        })
        .inner;
    if edited || shifted {
        actions.push(DesignAction::Edited.into());
    }
}

pub fn forget(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<TextEditState>(Id::new(EDITOR_ID)));
}

fn text_edit(ui: &mut Ui, id: Id, text: &mut String, view: Vec2) -> TextEditOutput {
    TextEdit::multiline(text)
        .id(id)
        .code_editor()
        .frame(Frame::new().inner_margin(Margin {
            left: GUTTER_WIDTH + TEXT_MARGIN,
            ..Margin::same(TEXT_MARGIN)
        }))
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, view.y))
        .layouter(&mut highlighted)
        .show(ui)
}

fn start_history(ctx: &Context, id: Id, text_bytes: usize) {
    let settings = Settings {
        max_undos: (UNDO_BYTES / text_bytes.max(EXPECTED_BYTES)).clamp(MIN_UNDOS, MAX_UNDOS),
        ..Settings::default()
    };
    let mut state = TextEditState::default();
    state.set_undoer(Undoer::with_settings(settings));
    state.store(ctx, id);
}

fn place_cursor_on(ctx: &Context, id: Id, text: &str, line: usize) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let cursor = CCursor::new(first_character_of(text, line));
    state.cursor.set_char_range(Some(CCursorRange::one(cursor)));
    state.store(ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
}

fn first_character_of(text: &str, line: usize) -> usize {
    let mut lines = text.split_inclusive('\n');
    let before: usize = lines
        .by_ref()
        .take(line.saturating_sub(1))
        .map(|line| line.chars().count())
        .sum();
    let indent = lines.next().map_or(0, |line| {
        line.chars()
            .take_while(|character| *character == ' ')
            .count()
    });
    before + indent
}

fn reveal_cursor(ui: &Ui, output: &TextEditOutput) {
    let Some(range) = output.cursor_range else {
        return;
    };
    let cursor = output
        .galley
        .pos_from_cursor(range.primary)
        .translate(output.galley_pos.to_vec2());
    ui.scroll_to_rect(cursor, Some(Align::Center));
}

fn line_numbers(ui: &Ui, output: &TextEditOutput, view: Rect) {
    let clip = ui.clip_rect();
    let gutter = Rect::from_min_max(
        pos2(view.left(), clip.top()),
        pos2(view.left() + f32::from(GUTTER_WIDTH), clip.bottom()),
    );
    let painter = ui.painter();
    painter.rect_filled(gutter, 0.0, ui.visuals().panel_fill);
    let font = TextStyle::Monospace.resolve(ui.style());
    let color = ui.visuals().weak_text_color();
    let rows = &output.galley.rows;
    let top = clip.top() - output.galley_pos.y;
    let first = rows.partition_point(|row| row.max_y() < top);
    for (index, row) in rows.iter().enumerate().skip(first) {
        let y = output.galley_pos.y + row.min_y();
        if y > clip.bottom() {
            break;
        }
        painter.text(
            pos2(gutter.right() - GUTTER_PADDING, y),
            Align2::RIGHT_TOP,
            index + 1,
            font.clone(),
            color,
        );
    }
}

type JobCache = FrameCache<Arc<LayoutJob>, JobBuilder>;

#[derive(Clone, Copy, Hash)]
struct Source<'a> {
    text: &'a str,
    font: &'a FontId,
    dark_mode: bool,
}

#[derive(Default)]
struct JobBuilder;

impl ComputerMut<Source<'_>, Arc<LayoutJob>> for JobBuilder {
    fn compute(&mut self, source: Source<'_>) -> Arc<LayoutJob> {
        let palette = SyntaxPalette::for_mode(source.dark_mode);
        let is_json = is_json(source.text);
        let mut job = LayoutJob::default();
        for row in source.text.split_inclusive('\n') {
            if is_json {
                append_row(&mut job, row, ResponseFormat::Json, &palette, source.font);
            } else {
                append_yaml_row(&mut job, row, &palette, source.font);
            }
        }
        Arc::new(job)
    }
}

fn highlighted(ui: &Ui, text: &dyn TextBuffer, _wrap_width: f32) -> Arc<Galley> {
    let font = TextStyle::Monospace.resolve(ui.style());
    let source = Source {
        text: text.as_str(),
        font: &font,
        dark_mode: ui.visuals().dark_mode,
    };
    let job = ui.memory_mut(|memory| memory.caches.cache::<JobCache>().get(source).clone());
    ui.fonts_mut(|fonts| fonts.layout_job(LayoutJob::clone(&job)))
}

#[cfg(test)]
mod tests {
    use super::first_character_of;

    #[test]
    fn a_line_starts_after_its_indentation() {
        let text = "ş: 1\n  b: 2\nc";
        assert_eq!(first_character_of(text, 1), 0);
        assert_eq!(first_character_of(text, 2), 7);
        assert_eq!(first_character_of(text, 3), 12);
        assert_eq!(first_character_of(text, 9), 13);
    }
}
