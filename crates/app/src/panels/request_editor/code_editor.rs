use eframe::egui::{vec2, ScrollArea, Ui};
use requestor_core::response::ResponseFormat;

use crate::widgets::variable_text_edit::{VariableHints, VariableTextEdit};

const SCROLL_SALT: &str = "scroll";
const MIN_ROWS: usize = 4;

pub struct Room {
    bottom: f32,
}

impl Room {
    pub fn within(ui: &Ui, height: f32) -> Self {
        Room {
            bottom: ui.cursor().top() + height,
        }
    }

    pub fn left(&self, ui: &Ui) -> f32 {
        self.bottom - ui.cursor().top()
    }
}

pub struct CodeEditor<'a> {
    text: &'a mut String,
    hints: &'a VariableHints,
    salt: &'a str,
    format: ResponseFormat,
    height: f32,
}

impl<'a> CodeEditor<'a> {
    pub fn new(text: &'a mut String, hints: &'a VariableHints, salt: &'a str, height: f32) -> Self {
        CodeEditor {
            text,
            hints,
            salt,
            format: ResponseFormat::Text,
            height,
        }
    }

    pub fn format(mut self, format: ResponseFormat) -> Self {
        self.format = format;
        self
    }

    pub fn show(self, ui: &mut Ui) -> bool {
        let id = ui.id().with(self.salt);
        let row_height = ui.text_style_height(&eframe::egui::TextStyle::Monospace);
        let height = self.height.max(row_height * MIN_ROWS as f32);
        ScrollArea::vertical()
            .id_salt(id.with(SCROLL_SALT))
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                VariableTextEdit::new(self.text, self.hints)
                    .multiline(MIN_ROWS)
                    .format(self.format)
                    .min_size(vec2(0.0, height))
                    .desired_width(f32::INFINITY)
                    .id(id)
                    .show(ui)
                    .changed()
            })
            .inner
    }
}
