mod completion;
mod hints;
mod hover_preview;
pub mod indentation;
mod inline_editor;
mod popup;
mod suggesting;
#[cfg(test)]
mod tests;
mod text_layout;

use eframe::egui::{
    FontSelection, Id, Margin, Response, TextBuffer, TextEdit, TextStyle, Ui, Vec2,
};
use requestor_core::response::ResponseFormat;

pub use hints::VariableHints;
pub use inline_editor::take_committed;
use popup::{PopupState, POPUP_STATE_SALT};
use text_layout::TextLayout;

pub const FIELD_MARGIN: Margin = Margin::symmetric(6, 5);
const EDITOR_MARGIN: Margin = Margin::same(8);

pub struct VariableTextEdit<'a> {
    text: &'a mut String,
    hints: Option<&'a VariableHints>,
    hint: Option<&'a str>,
    width: Option<f32>,
    password: bool,
    rows: Option<usize>,
    format: ResponseFormat,
    min_size: Vec2,
    id: Option<Id>,
}

impl<'a> VariableTextEdit<'a> {
    pub fn new(text: &'a mut String, hints: &'a VariableHints) -> Self {
        VariableTextEdit {
            hints: Some(hints),
            ..VariableTextEdit::plain(text)
        }
    }

    pub fn plain(text: &'a mut String) -> Self {
        VariableTextEdit {
            text,
            hints: None,
            hint: None,
            width: None,
            password: false,
            rows: None,
            format: ResponseFormat::Text,
            min_size: Vec2::ZERO,
            id: None,
        }
    }

    pub fn hint_text(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn desired_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    pub fn multiline(mut self, rows: usize) -> Self {
        self.rows = Some(rows);
        self
    }

    pub fn format(mut self, format: ResponseFormat) -> Self {
        self.format = format;
        self
    }

    pub fn min_size(mut self, min_size: Vec2) -> Self {
        self.min_size = min_size;
        self
    }

    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        let id = self.id.unwrap_or_else(|| ui.next_auto_id());
        let ctx = ui.ctx().clone();
        let state_id = id.with(POPUP_STATE_SALT);
        let mut state: PopupState = ctx.data(|data| data.get_temp(state_id)).unwrap_or_default();
        let mut changed = self.handle_keys(ui, id, &mut state);
        let highlighted = self.hints.filter(|_| !self.password);
        let layout = TextLayout {
            names: highlighted.map_or(&[], VariableHints::names),
            font: FontSelection::from(self.text_style()).resolve(ui.style()),
            multiline: self.rows.is_some(),
            format: self.format,
        };
        let mut layouter = |ui: &Ui, text: &dyn TextBuffer, wrap_width: f32| {
            layout.galley(ui, text.as_str(), wrap_width)
        };
        let mut edit = self.edit(id);
        if highlighted.is_some() {
            edit = edit.layouter(&mut layouter);
        }
        let output = edit.show(ui);
        let anchor = popup::anchor(&output, self.rows.is_some());
        if let Some(hints) = highlighted {
            let name = hover_preview::placeholder_under_pointer(self.text, &output);
            inline_editor::open_on_double_click(
                &ctx,
                id,
                &output.response.response,
                anchor,
                name,
                hints,
            );
        }
        let mut response = match highlighted {
            Some(hints) => hover_preview::attach(hints, self.text, &output),
            None => output.response.response,
        };
        inline_editor::show(&ctx, id);
        changed |= self.show_popup(&ctx, id, &response, anchor, &mut state);
        ctx.data_mut(|data| data.insert_temp(state_id, state));
        if changed {
            response.mark_changed();
        }
        response
    }

    fn suggestions(&self) -> &'a [String] {
        self.hints.map_or(&[], VariableHints::suggestions)
    }

    fn text_style(&self) -> TextStyle {
        match self.rows {
            Some(_) => TextStyle::Monospace,
            None => TextStyle::Body,
        }
    }

    fn edit(&mut self, id: Id) -> TextEdit<'_> {
        let style = self.text_style();
        let mut edit = match self.rows {
            Some(rows) => TextEdit::multiline(&mut *self.text)
                .desired_rows(rows)
                .min_size(self.min_size)
                .margin(EDITOR_MARGIN)
                .lock_focus(true),
            None => TextEdit::singleline(&mut *self.text).margin(FIELD_MARGIN),
        };
        edit = edit.id(id).font(style).password(self.password);
        if let Some(hint) = self.hint {
            edit = edit.hint_text(hint);
        }
        match self.width {
            Some(width) => edit.desired_width(width),
            None => edit,
        }
    }
}
