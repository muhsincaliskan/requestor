use eframe::egui::epaint::tessellator::path::rounded_rectangle;
use eframe::egui::{
    pos2, vec2, Align, Color32, FontId, Label, Layout, Painter, Pos2, Rect, RichText, ScrollArea,
    Sense, Shape, Stroke, Ui, UiBuilder, Vec2,
};

use crate::state::ImportForm;
use crate::theme::Weight;

const WELL_HEIGHT: f32 = 204.0;
const WELL_PADDING: f32 = 20.0;
const DASH_LENGTH: f32 = 6.0;
const DASH_GAP: f32 = 5.0;
const DASH_WIDTH: f32 = 1.5;
const ARROW_SIZE: Vec2 = vec2(30.0, 34.0);
const ARROW_STROKE: f32 = 2.5;
const ARROW_HEAD: f32 = 8.0;
const TITLE_TEXT: &str = "Drop files or paste here";
const TITLE_SIZE: f32 = 16.0;
const FORMATS_TEXT: &str = "A Postman export, an OpenAPI or WSDL file, a cURL command";
const READING_TEXT: &str = "Reading…";
const ERROR_HEIGHT: f32 = 52.0;
const LINE_GAP: f32 = 8.0;

pub fn show(ui: &mut Ui, form: &ImportForm, buttons: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), WELL_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_frame(ui, rect);
    let contents = UiBuilder::new()
        .max_rect(rect.shrink(WELL_PADDING))
        .layout(Layout::top_down(Align::Center));
    let ui = &mut ui.new_child(contents);
    ui.add_space(LINE_GAP);
    let (arrow_rect, _) = ui.allocate_exact_size(ARROW_SIZE, Sense::hover());
    paint_arrow(ui.painter(), arrow_rect, ui.visuals().hyperlink_color);
    ui.add_space(LINE_GAP);
    let title = FontId::new(TITLE_SIZE, Weight::SemiBold.family());
    ui.label(RichText::new(TITLE_TEXT).font(title));
    message(ui, form);
    ui.add_space(LINE_GAP);
    centered_row(ui, buttons);
}

fn message(ui: &mut Ui, form: &ImportForm) {
    if let Some(error) = &form.error {
        let text = RichText::new(error).color(ui.visuals().error_fg_color);
        ScrollArea::vertical()
            .max_height(ERROR_HEIGHT)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| ui.add(Label::new(text).wrap()));
            });
    } else if form.is_reading() {
        ui.weak(READING_TEXT);
    } else {
        ui.weak(FORMATS_TEXT);
    }
}

fn centered_row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    let id = ui.id().with(TITLE_TEXT);
    let known: f32 = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let indent = ((ui.available_width() - known) / 2.0).max(0.0);
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
        ui.horizontal(|ui| {
            ui.add_space(indent);
            let width = ui.horizontal(contents).response.rect.width();
            if width != known {
                ui.data_mut(|data| data.insert_temp(id, width));
                ui.ctx().request_repaint();
            }
        });
    });
}

fn paint_frame(ui: &Ui, rect: Rect) {
    let visuals = ui.visuals();
    let radius = visuals.menu_corner_radius;
    ui.painter()
        .rect_filled(rect, radius, visuals.extreme_bg_color);
    let mut outline: Vec<Pos2> = Vec::new();
    rounded_rectangle(&mut outline, rect.shrink(DASH_WIDTH / 2.0), radius.into());
    outline.extend(outline.first().copied());
    let stroke = Stroke::new(DASH_WIDTH, visuals.weak_text_color().gamma_multiply(0.6));
    let dashes = Shape::dashed_line(&outline, stroke, DASH_LENGTH, DASH_GAP);
    ui.painter().extend(dashes);
}

fn paint_arrow(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(ARROW_STROKE, color);
    let middle = rect.center().x;
    let tip = pos2(middle, rect.bottom() - ARROW_HEAD);
    painter.line_segment([rect.center_top(), tip], stroke);
    painter.add(Shape::line(
        vec![
            tip + vec2(-ARROW_HEAD, -ARROW_HEAD),
            tip,
            tip + vec2(ARROW_HEAD, -ARROW_HEAD),
        ],
        stroke,
    ));
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
}
