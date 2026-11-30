use crate::widgets::check_box;
use eframe::egui::{Popup, Ui};
use requestor_core::workspace::{SidebarOrder, SidebarSort};

use crate::widgets::{tool_button, ToolIcon};

const SORT_HINT: &str = "Sort";
const FOLDERS_FIRST_LABEL: &str = "Folders first";

pub(super) fn show(ui: &mut Ui, order: &mut SidebarOrder) -> bool {
    let hint = format!("{SORT_HINT}: {}", order.sort.label());
    let mut button = tool_button(ui, ToolIcon::Sort, &hint);
    if !order.is_manual() {
        button = button.highlight();
    }
    let mut changed = false;
    Popup::menu(&button).show(|ui| {
        for sort in SidebarSort::ALL {
            changed |= ui
                .radio_value(&mut order.sort, sort, sort.label())
                .changed();
        }
        ui.separator();
        changed |= check_box(ui, &mut order.folders_first, FOLDERS_FIRST_LABEL).changed();
    });
    changed
}
