use eframe::egui::{ComboBox, Ui};

pub const CHOOSE_FILE_LABEL: &str = "Choose .proto file…";
pub const CHANGE_FILE_HINT: &str =
    "Choose another .proto file, or the same one again after editing it";
const CHOOSE_LABEL: &str = "Choose message type";
const WIDTH: f32 = 220.0;

pub fn show(ui: &mut Ui, salt: &str, names: &[String], chosen: Option<&str>) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut picked = None;
    ComboBox::from_id_salt(salt)
        .width(WIDTH)
        .selected_text(chosen.unwrap_or(CHOOSE_LABEL))
        .show_ui(ui, |ui| {
            for name in names {
                if ui
                    .selectable_label(chosen == Some(name.as_str()), name)
                    .clicked()
                {
                    picked = Some(name.clone());
                }
            }
        });
    picked
}
