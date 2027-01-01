mod attention_dot;
mod check_box;
mod environment_color;
#[cfg(test)]
mod glyph_guard;
mod highlight;
mod icon_button;
mod icons;
mod list_row;
mod method_badge;
mod status_color;
mod text_width;

pub use attention_dot::attention_dot;
pub use check_box::check_box;
pub use environment_color::{environment_color, environment_swatch};
pub use highlight::{append_row, append_yaml_row, layout_row, SyntaxPalette};
pub use icon_button::{
    eye_button, ghost_button, icon_button, row_button, shows_row_button, ICON_BUTTON_SIZE,
};
pub use icons::{Icon, ICON_STROKE_WIDTH};
pub use list_row::{list_row, row_label};
pub use method_badge::{aligned_request_title, method_color, request_title};
pub use status_color::{status_color, success_color};
pub use text_width::text_width;

pub const UNSAVED_MARK: &str = " •";
pub const UNSAVED_DOT: &str = "•";
pub const PROTECTED_SEND_HINT: &str =
    "This environment is protected. Requestor asks before sending.";

pub mod action_button;
pub mod auth_editor;
pub mod capsule;
pub mod code_view;
pub mod key_value_table;
pub mod message_picker;
pub mod switch;
pub mod variable_text_edit;
