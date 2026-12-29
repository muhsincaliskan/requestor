use std::sync::Arc;

use eframe::egui::cache::{ComputerMut, FrameCache};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{Color32, FontId, Galley, Ui};
use requestor_core::response::ResponseFormat;

use crate::widgets::highlight::{append_with_variables, SyntaxPalette, VariablePalette};

const HIGHLIGHT_LIMIT_BYTES: usize = 64 * 1024;

pub struct TextLayout<'a> {
    pub names: &'a [String],
    pub font: FontId,
    pub multiline: bool,
    pub format: ResponseFormat,
}

impl TextLayout<'_> {
    pub fn galley(&self, ui: &Ui, text: &str, wrap_width: f32) -> Arc<Galley> {
        let visuals = ui.visuals();
        let source = Source {
            text,
            names: self.names,
            font: &self.font,
            format: self.format_for(text),
            dark_mode: visuals.dark_mode,
            colors: [
                visuals
                    .override_text_color
                    .unwrap_or_else(|| visuals.widgets.inactive.text_color()),
                visuals.hyperlink_color,
                visuals.error_fg_color,
            ],
        };
        let mut job = ui.memory_mut(|memory| memory.caches.cache::<JobCache>().get(source).clone());
        job.break_on_newline = self.multiline;
        if self.multiline {
            job.wrap = TextWrapping {
                max_width: wrap_width,
                ..Default::default()
            };
        }
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }

    fn format_for(&self, text: &str) -> ResponseFormat {
        if text.len() > HIGHLIGHT_LIMIT_BYTES {
            ResponseFormat::Text
        } else {
            self.format
        }
    }
}

type JobCache = FrameCache<LayoutJob, JobBuilder>;

#[derive(Clone, Copy, Hash)]
struct Source<'a> {
    text: &'a str,
    names: &'a [String],
    font: &'a FontId,
    format: ResponseFormat,
    dark_mode: bool,
    colors: [Color32; 3],
}

#[derive(Default)]
struct JobBuilder;

impl ComputerMut<Source<'_>, LayoutJob> for JobBuilder {
    fn compute(&mut self, source: Source<'_>) -> LayoutJob {
        let [plain, known, unknown] = source.colors;
        let variables = VariablePalette {
            names: source.names,
            plain,
            known,
            unknown,
        };
        let mut job = LayoutJob::default();
        append_with_variables(
            &mut job,
            source.text,
            source.format,
            &SyntaxPalette::for_mode(source.dark_mode),
            &variables,
            source.font,
        );
        job
    }
}
