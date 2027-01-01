use eframe::egui::{Label, RichText, Ui};

use crate::response::{ProtobufStage, ResponseView};
use crate::state::{Action, TabId};
use crate::widgets::message_picker;

const CHOOSE_FILE_LABEL: &str = "Choose .proto file…";
const CHOOSE_FILE_HINT: &str =
    "Read this response with the messages of a .proto file. Files it imports are found from its folder and the folders above it.";
const CHANGE_FILE_HINT: &str = "Choose another .proto file, or the same one again after editing it";
const SAVE_RECEIVED_LABEL: &str = "Save raw response…";
const SAVE_RECEIVED_HINT: &str = "Save the protobuf bytes exactly as they were received";
const MESSAGE_PICKER_ID: &str = "protobuf-message";
const NEEDS_SCHEMA_TEXT: &str =
    "This is a protobuf response. Choose the .proto file that describes it to read it as JSON.";
const NEEDS_MESSAGE_TEXT: &str = "Choose the message type of this response to read it as JSON.";
const ONE_UNKNOWN_FIELD: &str = "1 field is not in the schema";
const UNKNOWN_FIELDS_SUFFIX: &str = "fields are not in the schema";
const UNKNOWN_FIELDS_HINT: &str =
    "They are left out of the JSON. The schema may be older than the server, or the message type may be another one.";

pub fn choice(ui: &mut Ui, view: &mut ResponseView, tab: TabId, actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        let selection = view.protobuf_selection();
        let (label, hint) = match selection.file_name() {
            Some(name) => (name, CHANGE_FILE_HINT),
            None => (CHOOSE_FILE_LABEL, CHOOSE_FILE_HINT),
        };
        if ui.button(label).on_hover_text(hint).clicked() {
            actions.push(Action::ChooseProtoFile(tab));
        }
        if let Some(name) = message_picker::show(
            ui,
            MESSAGE_PICKER_ID,
            selection.message_names(),
            selection.message(),
        ) {
            view.choose_message(&name);
        }
        if ui
            .button(SAVE_RECEIVED_LABEL)
            .on_hover_text(SAVE_RECEIVED_HINT)
            .clicked()
        {
            actions.push(Action::ChooseReceivedBodyLocation(tab));
        }
        if let ProtobufStage::Decoded { unknown_fields } = view.protobuf_stage() {
            unknown_fields_note(ui, unknown_fields);
        }
    });
}

pub fn guidance(ui: &mut Ui, view: &ResponseView) -> bool {
    let text = match view.protobuf_stage() {
        ProtobufStage::Decoded { .. } => return false,
        ProtobufStage::NeedsSchema => RichText::new(NEEDS_SCHEMA_TEXT).weak(),
        ProtobufStage::NeedsMessage => RichText::new(NEEDS_MESSAGE_TEXT).weak(),
        ProtobufStage::Failed(reason) => RichText::new(reason).color(ui.visuals().error_fg_color),
    };
    ui.add(Label::new(text).wrap().selectable(true));
    true
}

fn unknown_fields_note(ui: &mut Ui, count: usize) {
    let text = match count {
        0 => return,
        1 => ONE_UNKNOWN_FIELD.to_string(),
        _ => format!("{count} {UNKNOWN_FIELDS_SUFFIX}"),
    };
    ui.colored_label(ui.visuals().warn_fg_color, text)
        .on_hover_text(UNKNOWN_FIELDS_HINT);
}
