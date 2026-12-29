#[cfg(test)]
mod tests;

use eframe::egui::containers::panel::PanelState;
use eframe::egui::{vec2, Id, Panel, Rect, Ui};
use requestor_core::workspace::{PaneArrangement, WindowLayout};

use crate::state::Action;

const REQUEST_BESIDE_ID: &str = "request-beside-response";
const REQUEST_ABOVE_ID: &str = "request-above-response";
const PLACED_SALT: &str = "placed";
const EGUI_RESIZE_SALT: &str = "__resize";
const OVERFLOW_TOLERANCE: f32 = 1.0;
const OVERFLOW_REASON: &str = "request panel grows to its content";

pub struct RequestSplit {
    arrangement: PaneArrangement,
    available: Rect,
    wanted: Rect,
}

impl RequestSplit {
    pub fn new(arrangement: PaneArrangement, layout: &WindowLayout, ui: &Ui) -> Self {
        let available = ui.available_rect_before_wrap();
        let share = layout.request_share(arrangement);
        let size = match arrangement {
            PaneArrangement::Stacked => vec2(available.width(), available.height() * share),
            PaneArrangement::SideBySide => vec2(available.width() * share, available.height()),
        };
        RequestSplit {
            arrangement,
            available,
            wanted: Rect::from_min_size(available.min, size),
        }
    }

    pub fn panel(&self, ui: &Ui) -> Panel {
        if self.is_new(ui) && !is_resizing(ui, self.id()) {
            self.place(ui);
        }
        match self.arrangement {
            PaneArrangement::Stacked => Panel::top(self.id()),
            PaneArrangement::SideBySide => Panel::left(self.id()),
        }
        .resizable(true)
    }

    pub fn remember(
        &self,
        ui: &Ui,
        layout: &mut WindowLayout,
        shown: Rect,
        actions: &mut Vec<Action>,
    ) {
        if is_resizing(ui, self.id()) {
            let share = self.length(shown) / self.length(self.available);
            if layout.remember_request_share(self.arrangement, share) {
                actions.push(Action::LayoutChanged);
            }
        } else if self.is_new(ui) {
            self.mark_placed(ui);
            if self.length(shown) > self.length(self.wanted) + OVERFLOW_TOLERANCE {
                ui.ctx().request_discard(OVERFLOW_REASON);
            }
        }
    }

    fn id(&self) -> Id {
        Id::new(match self.arrangement {
            PaneArrangement::Stacked => REQUEST_ABOVE_ID,
            PaneArrangement::SideBySide => REQUEST_BESIDE_ID,
        })
    }

    fn length(&self, rect: Rect) -> f32 {
        match self.arrangement {
            PaneArrangement::Stacked => rect.height(),
            PaneArrangement::SideBySide => rect.width(),
        }
    }

    fn is_new(&self, ui: &Ui) -> bool {
        let placed = ui.data(|data| data.get_temp::<Rect>(self.id().with(PLACED_SALT)));
        placed != Some(self.wanted)
    }

    fn place(&self, ui: &Ui) {
        let state = PanelState {
            outer_rect: self.wanted,
        };
        ui.data_mut(|data| data.insert_persisted(self.id(), state));
    }

    fn mark_placed(&self, ui: &Ui) {
        ui.data_mut(|data| data.insert_temp(self.id().with(PLACED_SALT), self.wanted));
    }
}

pub fn remember_sidebar(
    ui: &Ui,
    sidebar: Id,
    layout: &mut WindowLayout,
    shown: Rect,
    actions: &mut Vec<Action>,
) {
    if is_resizing(ui, sidebar) && layout.remember_sidebar_width(shown.width()) {
        actions.push(Action::LayoutChanged);
    }
}

fn is_resizing(ui: &Ui, panel: Id) -> bool {
    let handle = Some(panel.with(EGUI_RESIZE_SALT));
    ui.ctx().dragged_id() == handle || ui.ctx().drag_stopped_id() == handle
}
