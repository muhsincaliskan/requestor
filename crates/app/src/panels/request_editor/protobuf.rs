use eframe::egui::{Label, RichText, Ui};
use requestor_core::draft::{BodyDraft, BodyKind, FileSlot};
use requestor_core::protobuf::ProtoSchema;

use super::body::BEAUTIFY_LABEL;
use super::code_editor::{CodeEditor, Room};
use super::json_problem;
use crate::state::{Action, ProtoSchemaView, RequestFile, TabId};
use crate::widgets::message_picker::{
    self, CHANGE_FILE_HINT, CHOOSE_FILE_LABEL, CHOOSE_MESSAGE_LABEL,
};
use crate::widgets::variable_text_edit::VariableHints;

const EDITOR_SALT: &str = "body-protobuf";
const MESSAGE_PICKER_ID: &str = "body-protobuf-message";
const CHOOSE_FILE_HINT: &str =
    "The body is written as JSON and sent as protobuf. Files the schema imports are found from its folder and the folders above it.";
const SAMPLE_LABEL: &str = "Insert sample";
const SAMPLE_HINT: &str = "Write every field of the message with an empty value";
const SAVE_LABEL: &str = "Save encoded body…";
const SAVE_HINT: &str = "Save the bytes this request sends";
const NEEDS_SCHEMA_TEXT: &str =
    "Choose the .proto file that describes the body. You write JSON, and Requestor sends it as protobuf.";
const METHOD_PICKER_ID: &str = "body-grpc-method";
const CHOOSE_METHOD_LABEL: &str = "Choose method";
const NEEDS_SERVICE_TEXT: &str =
    "Choose the .proto file that describes the service. You pick a method and write its message as JSON.";
const NEEDS_METHOD_TEXT: &str = "Choose the method to call. The URL is only the server address.";
const NO_METHODS_TEXT: &str = "This .proto file has no service, so there is no method to call.";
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
            target_choice(ui, body, view) | text_tools(ui, body, view, tab, actions)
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

fn target_choice(ui: &mut Ui, body: &mut BodyDraft, view: &ProtoSchemaView) -> bool {
    let Some(schema) = view.usable() else {
        return false;
    };
    if body.kind == BodyKind::Grpc {
        return method_choice(ui, body, schema);
    }
    let chosen = Some(body.protobuf.message.as_str()).filter(|name| !name.is_empty());
    let names = schema.message_names().iter().map(String::as_str);
    match message_picker::show(ui, MESSAGE_PICKER_ID, CHOOSE_MESSAGE_LABEL, names, chosen) {
        Some(name) => {
            body.choose_proto_message(schema, &name);
            true
        }
        None => false,
    }
}

fn method_choice(ui: &mut Ui, body: &mut BodyDraft, schema: &ProtoSchema) -> bool {
    let chosen = body.chosen_proto_method(schema);
    let paths = schema.methods().iter().map(|method| method.path.as_str());
    let picked = message_picker::show(
        ui,
        METHOD_PICKER_ID,
        CHOOSE_METHOD_LABEL,
        paths,
        chosen.map(|method| method.path.as_str()),
    );
    match picked.and_then(|path| schema.method(&path)) {
        Some(method) => {
            body.choose_proto_method(schema, method);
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
    let Some(schema) = view
        .usable()
        .filter(|schema| body.is_proto_target_chosen(schema))
    else {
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
    if let Some(step) = next_step(body, view.usable()) {
        ui.add(Label::new(RichText::new(step).weak()).wrap());
    } else if let Some(reason) = view.mismatch(body) {
        problem(ui, reason);
    } else {
        json_problem::show(ui, &body.raw);
    }
}

fn next_step(body: &BodyDraft, schema: Option<&ProtoSchema>) -> Option<&'static str> {
    let calls_method = body.kind == BodyKind::Grpc;
    match schema {
        None if calls_method => Some(NEEDS_SERVICE_TEXT),
        None => Some(NEEDS_SCHEMA_TEXT),
        Some(schema) if calls_method && schema.methods().is_empty() => Some(NO_METHODS_TEXT),
        Some(schema) if body.is_proto_target_chosen(schema) => None,
        Some(_) if calls_method => Some(NEEDS_METHOD_TEXT),
        Some(_) => Some(NEEDS_MESSAGE_TEXT),
    }
}

fn problem(ui: &mut Ui, reason: &str) {
    let text = RichText::new(reason).color(ui.visuals().error_fg_color);
    ui.add(Label::new(text).wrap().selectable(true));
}
