use eframe::egui::{Frame, Grid, Ui};
use requestor_core::workspace::InterfaceSettings;

use crate::theme::Look;
use crate::widgets::{action_button, ghost_button, icon_button, row_button, Icon};

pub const GALLERY_FLAG: &str = "--component-gallery";
const TITLE: &str = "Requestor components";
const DARK_TITLE: &str = "Dark";
const LIGHT_TITLE: &str = "Light";
const PRIMARY_LABEL: &str = "Send";
const NORMAL_LABEL: &str = "Save";
const DESTRUCTIVE_LABEL: &str = "Delete";
const ICON_COLUMN: &str = "Icon";
const FRAMED_COLUMN: &str = "Framed";
const GHOST_COLUMN: &str = "Ghost";
const ROW_COLUMN: &str = "Row (hovered)";
const GRID_ID: &str = "component-gallery-grid";

pub fn run() -> eframe::Result {
    eframe::run_native(
        TITLE,
        eframe::NativeOptions::default(),
        Box::new(|creation_context| {
            crate::theme::install_fonts(&creation_context.egui_ctx);
            Ok(Box::new(ComponentGallery))
        }),
    )
}

struct ComponentGallery;

impl eframe::App for ComponentGallery {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let look = Look::of(&InterfaceSettings::default());
        look.apply(ui.ctx());
        ui.columns(2, |columns| {
            for (column, dark_mode) in columns.iter_mut().zip([true, false]) {
                column.style_mut().visuals = look.visuals(dark_mode);
                let fill = column.visuals().panel_fill;
                Frame::new()
                    .fill(fill)
                    .inner_margin(column.spacing().window_margin)
                    .show(column, |ui| themed(ui, dark_mode));
            }
        });
    }
}

fn themed(ui: &mut Ui, dark_mode: bool) {
    ui.heading(if dark_mode { DARK_TITLE } else { LIGHT_TITLE });
    ui.horizontal(|ui| {
        action_button::primary(ui, PRIMARY_LABEL);
        let _ = ui.button(NORMAL_LABEL);
        action_button::destructive(ui, DESTRUCTIVE_LABEL);
    });
    Grid::new((GRID_ID, dark_mode))
        .striped(true)
        .show(ui, |ui| {
            for heading in [ICON_COLUMN, FRAMED_COLUMN, GHOST_COLUMN, ROW_COLUMN] {
                ui.strong(heading);
            }
            ui.end_row();
            for icon in Icon::ALL {
                ui.label(format!("{icon:?}"));
                icon_button(ui, icon, ICON_COLUMN);
                ghost_button(ui, icon, ICON_COLUMN);
                row_button(ui, icon, ICON_COLUMN, true);
                ui.end_row();
            }
        });
}
