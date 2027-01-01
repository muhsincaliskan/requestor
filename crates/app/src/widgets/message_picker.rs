use eframe::egui::{ComboBox, Ui};

pub const CHOOSE_FILE_LABEL: &str = "Choose .proto file…";
pub const CHANGE_FILE_HINT: &str =
    "Choose another .proto file, or the same one again after editing it";
pub const CHOOSE_MESSAGE_LABEL: &str = "Choose message type";
const WIDTH: f32 = 220.0;

pub fn show<'n>(
    ui: &mut Ui,
    salt: &str,
    prompt: &str,
    names: impl ExactSizeIterator<Item = &'n str>,
    chosen: Option<&str>,
) -> Option<String> {
    if names.len() == 0 {
        return None;
    }
    let mut picked = None;
    ComboBox::from_id_salt(salt)
        .width(WIDTH)
        .selected_text(chosen.unwrap_or(prompt))
        .show_ui(ui, |ui| {
            for name in names {
                if ui.selectable_label(chosen == Some(name), name).clicked() {
                    picked = Some(name.to_string());
                }
            }
        });
    picked
}
