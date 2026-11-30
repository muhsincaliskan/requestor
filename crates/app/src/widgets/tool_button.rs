use eframe::egui::{
    pos2, vec2, Painter, Popup, Pos2, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

const TOOL_BUTTON_SIZE: f32 = 24.0;
const ROW_TOOL_BUTTON_SIZE: f32 = 20.0;
const TOOL_STROKE_WIDTH: f32 = 1.5;
const PLUS_HALF: f32 = 5.0;
const ARROW_HALF_LENGTH: f32 = 5.0;
const ARROW_HEAD: f32 = 3.0;
const TRAY_HALF_WIDTH: f32 = 5.0;
const TRAY_DROP: f32 = 6.0;
const SORT_GAP: f32 = 3.5;

#[derive(Clone, Copy)]
pub enum ToolIcon {
    Add,
    Import,
    Sort,
}

impl ToolIcon {
    fn paint(self, painter: &Painter, center: Pos2, stroke: Stroke) {
        match self {
            ToolIcon::Add => {
                painter.line_segment(
                    [center - vec2(PLUS_HALF, 0.0), center + vec2(PLUS_HALF, 0.0)],
                    stroke,
                );
                painter.line_segment(
                    [center - vec2(0.0, PLUS_HALF), center + vec2(0.0, PLUS_HALF)],
                    stroke,
                );
            }
            ToolIcon::Import => {
                let tip = center + vec2(0.0, ARROW_HEAD);
                arrow(
                    painter,
                    tip - vec2(0.0, ARROW_HALF_LENGTH * 2.0),
                    tip,
                    stroke,
                );
                let floor = center.y + TRAY_DROP;
                painter.line_segment(
                    [
                        pos2(center.x - TRAY_HALF_WIDTH, floor),
                        pos2(center.x + TRAY_HALF_WIDTH, floor),
                    ],
                    stroke,
                );
            }
            ToolIcon::Sort => {
                let up = center - vec2(SORT_GAP, 0.0);
                let down = center + vec2(SORT_GAP, 0.0);
                arrow(
                    painter,
                    up + vec2(0.0, ARROW_HALF_LENGTH),
                    up - vec2(0.0, ARROW_HALF_LENGTH),
                    stroke,
                );
                arrow(
                    painter,
                    down - vec2(0.0, ARROW_HALF_LENGTH),
                    down + vec2(0.0, ARROW_HALF_LENGTH),
                    stroke,
                );
            }
        }
    }
}

fn arrow(painter: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    painter.line_segment([from, to], stroke);
    let back = if to.y > from.y {
        -ARROW_HEAD
    } else {
        ARROW_HEAD
    };
    painter.line_segment([to, to + vec2(-ARROW_HEAD, back)], stroke);
    painter.line_segment([to, to + vec2(ARROW_HEAD, back)], stroke);
}

pub fn tool_button(ui: &mut Ui, icon: ToolIcon, hint: &str) -> Response {
    let response = allocate(ui, TOOL_BUTTON_SIZE);
    paint(ui, &response, icon, true);
    response.on_hover_text(hint)
}

pub fn row_tool_button(ui: &mut Ui, icon: ToolIcon, hint: &str, row_hovered: bool) -> Response {
    let response = allocate(ui, ROW_TOOL_BUTTON_SIZE);
    let menu_open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    if row_hovered || menu_open {
        paint(ui, &response, icon, response.hovered() || menu_open);
    }
    response.on_hover_text(hint)
}

fn allocate(ui: &mut Ui, size: f32) -> Response {
    ui.allocate_exact_size(Vec2::splat(size), Sense::click()).1
}

fn paint(ui: &Ui, response: &Response, icon: ToolIcon, framed: bool) {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let visuals = ui.style().interact(response);
    if framed {
        let fill = if response.hovered() {
            visuals.bg_fill
        } else {
            visuals.weak_bg_fill
        };
        ui.painter().rect(
            rect,
            visuals.corner_radius,
            fill,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
    }
    let stroke = Stroke::new(TOOL_STROKE_WIDTH, visuals.fg_stroke.color);
    icon.paint(ui.painter(), rect.center(), stroke);
}
