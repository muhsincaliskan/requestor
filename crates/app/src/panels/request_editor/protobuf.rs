use eframe::egui::{Label, RichText, Ui};
use requestor_core::draft::{BodyDraft, FileSlot};

use super::body::BEAUTIFY_LABEL;
use super::code_editor::{CodeEditor, Room};
use super::json_problem;
use crate::state::{Action, ProtoSchemaView, RequestFile, TabId};
use crate::widgets::message_picker;
use crate::widgets::variable_text_edit::VariableHints;

const EDITOR_SALT: &str = "body-protobuf";
const MESSAGE_PICKER_ID: &str = "body-protobuf-message";
const CHOOSE_FILE_LABEL: &str = "Choose .proto file…";
const CHOOSE_FILE_HINT: &str =
    "The body is written as JSON and sent as protobuf. Files the schema imports are found from its folder and the folders above it.";
const CHANGE_FILE_HINT: &str = "Choose another .proto file, or the same one again after editing it";
const SAMPLE_LABEL: &str = "Insert sample";
const SAMPLE_HINT: &str = "Write every field of the message with an empty value";
const SAVE_LABEL: &str = "Save encoded body…";
const SAVE_HINT: &str = "Save the protobuf bytes this request sends";
const NEEDS_SCHEMA_TEXT: &str =
    "Choose the .proto file that describes the body. You write JSON, and Requestor sends it as protobuf.";
const NEEDS_MESSAGE_TEXT: &str = "Choose the message type of the body.";

pub(super) fn show(
    ui: &mut Ui,
    body: &mut BodyDraft,
    view: &mut ProtoSchemaView,
    tab: TabId,
    hints: &VariableHints,
    room: &Room,
    actions: &mut Vec<Action>,
) -> bool {
    view.follow(&body.protobuf.schema_path);
    let changed = ui
        .horizontal_wrapped(|ui| {
            schema_button(ui, view, tab, actions);
            message_choice(ui, body, view) | text_tools(ui, body, view, tab, actions)
        })
        .inner;
    guidance(ui, body, view);
    let format = body.raw_language().format();
    let height = room.left(ui);
    changed
        | CodeEditor::new(&mut body.raw, hints, EDITOR_SALT, height)
            .format(format)
            .show(ui)
}

fn schema_button(ui: &mut Ui, view: &ProtoSchemaView, tab: TabId, actions: &mut Vec<Action>) {
    let (label, hint) = match view.file_name() {
        Some(name) => (name, CHANGE_FILE_HINT),
        None => (CHOOSE_FILE_LABEL, CHOOSE_FILE_HINT),
    };
    if ui.button(label).on_hover_text(hint).clicked() {
        actions.push(Action::ChooseRequestFile(RequestFile {
            tab,
            slot: FileSlot::ProtoSchema,
        }));
    }
}

fn message_choice(ui: &mut Ui, body: &mut BodyDraft, view: &ProtoSchemaView) -> bool {
    let Some(schema) = view.usable() else {
        return false;
    };
    let chosen = Some(body.protobuf.message.as_str()).filter(|name| !name.is_empty());
    match message_picker::show(ui, MESSAGE_PICKER_ID, schema.message_names(), chosen) {
        Some(name) => {
            body.choose_proto_message(schema, &name);
            true
        }
        None => false,
    }
}

fn text_tools(
    ui: &mut Ui,
    body: &mut BodyDraft,
    view: &ProtoSchemaView,
    tab: TabId,
    actions: &mut Vec<Action>,
) -> bool {
    let Some(schema) = view.usable().filter(|_| !body.protobuf.message.is_empty()) else {
        return false;
    };
    if body.raw.trim().is_empty() {
        let sample = ui.button(SAMPLE_LABEL).on_hover_text(SAMPLE_HINT);
        return sample.clicked() && body.insert_proto_sample(schema);
    }
    let beautified = ui.button(BEAUTIFY_LABEL).clicked() && body.beautify();
    if ui.button(SAVE_LABEL).on_hover_text(SAVE_HINT).clicked() {
        actions.push(Action::ChooseEncodedBodyLocation(tab));
    }
    beautified
}

fn guidance(ui: &mut Ui, body: &BodyDraft, view: &mut ProtoSchemaView) {
    if let Some(reason) = view.failure() {
        return problem(ui, reason);
    }
    if view.usable().is_none() {
        ui.add(Label::new(RichText::new(NEEDS_SCHEMA_TEXT).weak()).wrap());
    } else if body.protobuf.message.is_empty() {
        ui.add(Label::new(RichText::new(NEEDS_MESSAGE_TEXT).weak()).wrap());
    } else if let Some(reason) = view.mismatch(body) {
        problem(ui, reason);
    } else {
        json_problem::show(ui, &body.raw);
    }
}

fn problem(ui: &mut Ui, reason: &str) {
    let text = RichText::new(reason).color(ui.visuals().error_fg_color);
    ui.add(Label::new(text).wrap().selectable(true));
}
