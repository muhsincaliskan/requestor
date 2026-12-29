use eframe::egui::{
    Button, Color32, Grid, Label, RichText, ScrollArea, TextStyle, TextWrapMode, Ui,
};

use super::cookie::CookieEntry;
use crate::response::ResponseView;
use crate::state::Action;

const COPY_LABEL: &str = "Copy";
const HEADERS_GRID_ID: &str = "response-headers";
const COOKIES_GRID_ID: &str = "response-cookies";
const NO_HEADERS_TEXT: &str = "This response has no headers.";
const NO_COOKIES_TEXT: &str = "This response did not set any cookies.";
const GRID_SPACING: [f32; 2] = [16.0, 4.0];
const NAME_SHARE: f32 = 0.3;
const ATTRIBUTES_SHARE: f32 = 0.3;
const COPY_COLUMN_WIDTH: f32 = 48.0;

struct ListWidths {
    name: f32,
    value: f32,
    attributes: f32,
}

impl ListWidths {
    fn of_headers<'a>(ui: &Ui, names: impl Iterator<Item = &'a str>) -> Self {
        ListWidths::fit(ui, names, 2.0, 0.0)
    }

    fn of_cookies<'a>(ui: &Ui, names: impl Iterator<Item = &'a str>) -> Self {
        ListWidths::fit(ui, names, 3.0, ATTRIBUTES_SHARE)
    }

    fn fit<'a>(
        ui: &Ui,
        names: impl Iterator<Item = &'a str>,
        gaps: f32,
        attributes_share: f32,
    ) -> Self {
        let taken = COPY_COLUMN_WIDTH + gaps * GRID_SPACING[0];
        let flexible = (ui.available_width() - taken).max(0.0);
        let name = longest(ui, names).min(flexible * NAME_SHARE);
        let attributes = flexible * attributes_share;
        ListWidths {
            name,
            value: flexible - name - attributes,
            attributes,
        }
    }
}

fn longest<'a>(ui: &Ui, texts: impl Iterator<Item = &'a str>) -> f32 {
    let font = TextStyle::Body.resolve(ui.style());
    texts
        .map(|text| {
            let galley =
                ui.painter()
                    .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
            galley.size().x.ceil()
        })
        .fold(0.0, f32::max)
}

fn cell(ui: &mut Ui, width: f32, text: RichText) {
    ui.vertical(|ui| {
        ui.set_width(width);
        let label = Label::new(text).selectable(true);
        ui.add(label.wrap_mode(TextWrapMode::Wrap));
    });
}

fn copy_button(ui: &mut Ui, text: &str, actions: &mut Vec<Action>) {
    let label = RichText::new(COPY_LABEL).small().weak();
    if ui.add(Button::new(label).frame(false)).clicked() {
        actions.push(Action::CopyText(text.to_string()));
    }
}

pub fn headers(ui: &mut Ui, view: &ResponseView, actions: &mut Vec<Action>) {
    if view.headers.is_empty() {
        ui.weak(NO_HEADERS_TEXT);
        return;
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let widths =
            ListWidths::of_headers(ui, view.headers.iter().map(|header| header.name.as_str()));
        Grid::new(HEADERS_GRID_ID)
            .num_columns(3)
            .spacing(GRID_SPACING)
            .striped(true)
            .show(ui, |ui| {
                for header in &view.headers {
                    cell(ui, widths.name, RichText::new(&header.name).strong());
                    cell(ui, widths.value, RichText::new(&header.value).monospace());
                    copy_button(ui, &header.value, actions);
                    ui.end_row();
                }
            });
    });
}

pub fn cookies(ui: &mut Ui, view: &ResponseView, actions: &mut Vec<Action>) {
    if view.cookies().next().is_none() {
        ui.weak(NO_COOKIES_TEXT);
        return;
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let widths =
            ListWidths::of_cookies(ui, view.cookies().map(|raw| CookieEntry::parse(raw).name));
        Grid::new(COOKIES_GRID_ID)
            .num_columns(4)
            .spacing(GRID_SPACING)
            .striped(true)
            .show(ui, |ui| {
                for raw in view.cookies() {
                    let cookie = CookieEntry::parse(raw);
                    cell(ui, widths.name, RichText::new(cookie.name).strong());
                    cell(ui, widths.value, RichText::new(cookie.value).monospace());
                    cell(
                        ui,
                        widths.attributes,
                        RichText::new(cookie.attributes).weak(),
                    );
                    copy_button(ui, raw, actions);
                    ui.end_row();
                }
            });
    });
}
