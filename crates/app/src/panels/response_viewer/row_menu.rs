use eframe::egui::{Response, Ui};

use crate::response::ResponseBuffer;

const COPY_VALUE: &str = "Copy value";
const COPY_LINE: &str = "Copy line";

pub(super) fn attach(
    response: &Response,
    buffer: &ResponseBuffer,
    row: usize,
    closing: Option<usize>,
) {
    response.context_menu(|ui| show(ui, buffer, row, closing));
}

fn show(ui: &mut Ui, buffer: &ResponseBuffer, row: usize, closing: Option<usize>) {
    if let Some(value) = buffer.value_at(row, closing) {
        if ui.button(COPY_VALUE).clicked() {
            ui.ctx().copy_text(value);
            ui.close();
        }
    }
    if ui.button(COPY_LINE).clicked() {
        ui.ctx().copy_text(buffer.line_at(row).to_string());
        ui.close();
    }
}
