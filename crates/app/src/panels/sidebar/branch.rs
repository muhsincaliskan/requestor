use eframe::egui::collapsing_header::CollapsingState;
use eframe::egui::{
    pos2, vec2, Align2, Color32, Id, Rect, Response, RichText, Sense, Stroke, StrokeKind,
    TextStyle, TextWrapMode, Ui, UiBuilder, WidgetInfo, WidgetText, WidgetType,
};

use super::{follow, section_title};
use crate::widgets::{shows_row_button, Icon, ICON_BUTTON_SIZE, ICON_STROKE_WIDTH};

const FILTERED_KEY: &str = "filtered";
const ICON_WIDTH: f32 = 16.0;
const ICON_GAP: f32 = 6.0;
const DETAIL_GAP: f32 = 6.0;
const HOVER_RADIUS: f32 = 6.0;
const ACTIVE_DOT_RADIUS: f32 = 3.0;
const ACTIVE_DOT_SPACE: f32 = 14.0;

pub(super) struct BranchRow<'a> {
    name: &'a str,
    icon: Option<Icon>,
    strong: bool,
    count: Option<usize>,
    detail: Option<(Option<Color32>, &'a str)>,
    holds_active: bool,
}

impl<'a> BranchRow<'a> {
    pub fn section(name: &'a str) -> Self {
        BranchRow {
            name,
            icon: None,
            strong: true,
            count: None,
            detail: None,
            holds_active: false,
        }
    }

    pub fn collection(name: &'a str) -> Self {
        BranchRow {
            icon: Some(Icon::Collection),
            ..BranchRow::section(name)
        }
    }

    pub fn folder(name: &'a str) -> Self {
        BranchRow {
            icon: Some(Icon::Folder),
            strong: false,
            ..BranchRow::section(name)
        }
    }

    pub fn count(self, count: usize) -> Self {
        BranchRow {
            count: Some(count),
            ..self
        }
    }

    pub fn detail(self, dot: Option<Color32>, text: &'a str) -> Self {
        BranchRow {
            detail: Some((dot, text)),
            ..self
        }
    }

    pub fn holds_active(self, holds_active: bool) -> Self {
        BranchRow {
            holds_active,
            ..self
        }
    }

    fn paint(&self, ui: &Ui, response: &Response, openness: f32, hovered: bool) {
        let rect = response.rect;
        let muted = ui.visuals().weak_text_color();
        if hovered {
            ui.painter()
                .rect_filled(rect, HOVER_RADIUS, ui.visuals().faint_bg_color);
        }
        if response.has_focus() {
            let stroke = ui.visuals().selection.stroke;
            ui.painter()
                .rect_stroke(rect, HOVER_RADIUS, stroke, StrokeKind::Inside);
        }
        let mut left = rect.left() + ui.spacing().indent / 2.0;
        let stroke = Stroke::new(ICON_STROKE_WIDTH, muted);
        Icon::paint_disclosure(ui.painter(), pos2(left, rect.center().y), openness, stroke);
        left = rect.left() + ui.spacing().indent + ICON_GAP / 2.0;
        if let Some(icon) = self.icon {
            let color = if self.holds_active {
                ui.visuals().hyperlink_color
            } else {
                muted
            };
            let center = pos2(left + ICON_WIDTH / 2.0, rect.center().y);
            icon.paint(ui.painter(), center, Stroke::new(ICON_STROKE_WIDTH, color));
            left += ICON_WIDTH + ICON_GAP;
        }
        let right = self.paint_detail(ui, rect);
        self.paint_name(ui, response, left, right, openness <= 0.0);
    }

    fn paint_count(&self, ui: &Ui, slot: Rect) {
        if let Some(count) = self.count {
            ui.painter().text(
                slot.center(),
                Align2::CENTER_CENTER,
                count,
                TextStyle::Small.resolve(ui.style()),
                ui.visuals().weak_text_color(),
            );
        }
    }

    fn paint_detail(&self, ui: &Ui, rect: Rect) -> f32 {
        let muted = ui.visuals().weak_text_color();
        let slot_left = rect.right() - ICON_BUTTON_SIZE;
        let Some((dot, text)) = self.detail else {
            return slot_left;
        };
        let limit = (rect.width() / 2.0 - ICON_BUTTON_SIZE).max(0.0);
        let galley = WidgetText::from(RichText::new(text).color(muted)).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            limit,
            TextStyle::Body,
        );
        let mut left = slot_left - galley.size().x;
        let top = rect.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(left, top), galley, muted);
        if let Some(color) = dot {
            left -= DETAIL_GAP + ACTIVE_DOT_RADIUS;
            ui.painter()
                .circle_filled(pos2(left, rect.center().y), ACTIVE_DOT_RADIUS, color);
        }
        left - DETAIL_GAP
    }

    fn paint_name(&self, ui: &Ui, response: &Response, left: f32, right: f32, closed: bool) {
        let shows_dot = self.holds_active && closed;
        let dot_space = if shows_dot { ACTIVE_DOT_SPACE } else { 0.0 };
        let name = if self.strong {
            section_title(ui, self.name)
        } else {
            RichText::new(self.name)
        };
        let galley = WidgetText::from(name).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            (right - left - dot_space).max(0.0),
            TextStyle::Body,
        );
        let middle = response.rect.center().y;
        let end = left + galley.size().x;
        if galley.elided {
            response.clone().on_hover_text(self.name);
        }
        let top = middle - galley.size().y / 2.0;
        ui.painter()
            .galley(pos2(left, top), galley, ui.visuals().text_color());
        if shows_dot {
            ui.painter().circle_filled(
                pos2(end + ACTIVE_DOT_SPACE / 2.0, middle),
                ACTIVE_DOT_RADIUS,
                ui.visuals().hyperlink_color,
            );
        }
    }
}

pub(super) fn show(
    ui: &mut Ui,
    id: Id,
    filtered: bool,
    row: BranchRow,
    body: impl FnOnce(&mut Ui),
) -> Response {
    show_with_button(ui, id, filtered, row, |_, _| None, body)
}

pub(super) fn show_with_button(
    ui: &mut Ui,
    id: Id,
    filtered: bool,
    row: BranchRow,
    button: impl FnOnce(&mut Ui, bool) -> Option<Response>,
    body: impl FnOnce(&mut Ui),
) -> Response {
    let node = if filtered { id.with(FILTERED_KEY) } else { id };
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), node, filtered);
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, node, Sense::click_and_drag());
    if response.clicked() {
        state.toggle(ui);
        follow::keep_as_user_left_it(ui.ctx(), node);
    }
    if filtered {
        state.set_open(true);
    }
    let open = state.is_open();
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::CollapsingHeader,
            ui.is_enabled(),
            open,
            row.name,
        )
    });
    let hovered = ui.rect_contains_pointer(rect);
    let openness = state.openness(ui.ctx());
    row.paint(ui, &response, openness, hovered);
    let slot = Rect::from_min_max(pos2(rect.right() - ICON_BUTTON_SIZE, rect.top()), rect.max);
    let button = button(&mut ui.new_child(UiBuilder::new().max_rect(slot)), hovered);
    let shows_count = match button {
        Some(button) => openness <= 0.0 && !shows_row_button(ui, &button, hovered),
        None => true,
    };
    if shows_count {
        row.paint_count(ui, slot);
    }
    state.show_body_indented(&response, ui, body);
    response
}
