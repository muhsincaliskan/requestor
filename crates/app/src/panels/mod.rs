mod api_design;
mod code_panel;
mod import_toast;
mod layout;
mod overlays;
mod request_editor;
mod response_viewer;
mod sidebar;
mod status_bar;
mod tab_strip;
mod toolbar;
mod welcome;

use std::path::PathBuf;

use eframe::egui::{
    Align2, CentralPanel, Color32, FontId, Frame, Id, LayerId, Margin, Order, Panel, TextStyle, Ui,
};

use requestor_core::workspace::{InterfaceSettings, PaneArrangement, WindowLayout};

use crate::state::{Action, AppState};
use layout::RequestSplit;

pub use overlays::reveal_about;

const TOOLBAR_ID: &str = "toolbar";
const STATUS_BAR_ID: &str = "status-bar";
const SIDEBAR_ID: &str = "sidebar";
const TAB_STRIP_ID: &str = "tab-strip";
const CODE_PANEL_ID: &str = "code-panel";
const CODE_PANEL_WIDTH: f32 = 380.0;
const CONTENT_MARGIN: i8 = 14;
const DROP_HINT: &str = "Drop to import";
const DROP_LAYER_ID: &str = "drop-hint";
const DROP_SHADE: Color32 = Color32::from_black_alpha(140);
const BAR_MARGIN_X: i8 = 12;
const BAR_MARGIN_Y: i8 = 6;

pub fn show(ui: &mut Ui, state: &mut AppState, now: f64, actions: &mut Vec<Action>) {
    if state.design.is_none() {
        api_design::forget(ui.ctx());
    }
    let toolbar = Panel::top(TOOLBAR_ID)
        .frame(bar_frame(ui))
        .show(ui, |ui| toolbar::show(ui, state, actions));
    toolbar::environment_strip(ui, toolbar.response.rect, state);
    Panel::bottom(STATUS_BAR_ID)
        .frame(bar_frame(ui))
        .show(ui, |ui| status_bar::show(ui, state, now, actions));
    let interface = state.interface().clone();
    if interface.show_sidebar && interface.show_workbench {
        let shown = sidebar_panel(ui, &interface, &state.workspace.session.layout)
            .show(ui, |ui| sidebar::show(ui, state, actions));
        let layout = &mut state.workspace.session.layout;
        layout::remember_sidebar(
            ui,
            Id::new(SIDEBAR_ID),
            layout,
            shown.response.rect,
            actions,
        );
    }
    CentralPanel::default()
        .frame(content_frame(ui))
        .show(ui, |ui| {
            if interface.show_workbench || !interface.show_sidebar {
                workbench(ui, state, &interface, actions);
            } else {
                sidebar::show(ui, state, actions);
            }
        });
    overlays::show(ui.ctx(), state, actions);
    import_toast::show(ui.ctx(), state, now, actions);
    import_dropped_files(ui, actions);
    show_drop_hint(ui);
}

fn show_drop_hint(ui: &Ui) {
    if ui.input(|input| input.raw.hovered_files.is_empty()) {
        return;
    }
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Foreground, Id::new(DROP_LAYER_ID)));
    let screen = ui.ctx().content_rect();
    painter.rect_filled(screen, 0.0, DROP_SHADE);
    let font: FontId = TextStyle::Heading.resolve(ui.style());
    painter.text(
        screen.center(),
        Align2::CENTER_CENTER,
        DROP_HINT,
        font,
        Color32::WHITE,
    );
}

fn import_dropped_files(ui: &Ui, actions: &mut Vec<Action>) {
    let paths: Vec<PathBuf> = ui.input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .collect()
    });
    if !paths.is_empty() {
        actions.push(Action::FilesDropped(paths));
    }
}

fn bar_frame(ui: &Ui) -> Frame {
    Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(BAR_MARGIN_X, BAR_MARGIN_Y))
}

fn content_frame(ui: &Ui) -> Frame {
    Frame::central_panel(ui.style()).inner_margin(Margin::same(CONTENT_MARGIN))
}

fn sidebar_panel(ui: &Ui, interface: &InterfaceSettings, layout: &WindowLayout) -> Panel {
    let panel = if interface.sidebars_swapped {
        Panel::right(SIDEBAR_ID)
    } else {
        Panel::left(SIDEBAR_ID)
    };
    panel
        .frame(content_frame(ui))
        .resizable(true)
        .default_size(layout.sidebar_width())
        .min_size(WindowLayout::MIN_SIDEBAR_WIDTH)
        .max_size(WindowLayout::MAX_SIDEBAR_WIDTH)
}

fn workbench(
    ui: &mut Ui,
    state: &mut AppState,
    interface: &InterfaceSettings,
    actions: &mut Vec<Action>,
) {
    Panel::top(TAB_STRIP_ID)
        .frame(bar_frame(ui))
        .show(ui, |ui| tab_strip::show(ui, state, actions));
    let Some(tab) = state.active_tab else {
        if let Some(design) = &mut state.design {
            api_design::show(ui, design, interface.autosave, actions);
            return;
        }
        welcome::show(ui, actions);
        return;
    };
    if let Some(panel) = &state.code_panel {
        Panel::right(CODE_PANEL_ID)
            .frame(content_frame(ui))
            .resizable(true)
            .default_size(CODE_PANEL_WIDTH)
            .show(ui, |ui| code_panel::show(ui, panel, actions));
    }
    let split = RequestSplit::new(
        PaneArrangement::of(interface.two_pane_view),
        &state.workspace.session.layout,
        ui,
    );
    let shown = split
        .panel(ui)
        .frame(content_frame(ui))
        .show(ui, |ui| request_editor::show(ui, state, tab, actions));
    let layout = &mut state.workspace.session.layout;
    split.remember(ui, layout, shown.response.rect, actions);
    CentralPanel::default()
        .frame(content_frame(ui))
        .show(ui, |ui| response_viewer::show(ui, state, tab, actions));
}
