use eframe::egui::{Align, ComboBox, Layout, Ui};
use requestor_core::draft::{BodyDraft, BodyKind, FileSlot, RawLanguage, RequestDraft};
use requestor_core::soap::{SoapVersion, SOAP_ACTION_HEADER};

use super::code_editor::{CodeEditor, Room};
use super::{graphql, json_problem, protobuf};
use crate::state::{Action, RequestFile, RequestTab, TabId};
use crate::widgets::key_value_table::KeyValueTable;
use crate::widgets::variable_text_edit::{VariableHints, VariableTextEdit};

const LANGUAGE_SALT: &str = "body-language";
const URLENCODED_SALT: &str = "body-urlencoded";
const FORMDATA_SALT: &str = "body-formdata";
const FILE_SALT: &str = "body-file";
const RAW_SALT: &str = "body-raw";
const SOAP_ACTION_SALT: &str = "body-soap-action";
const FILE_HINT: &str = "Path of the file to send";
const CHOOSE_FILE_LABEL: &str = "Choose file…";
const SOAP_ACTION_HINT: &str = "Optional, for example urn:GetUser";
const SOAP_ACTION_WIDTH: f32 = 320.0;
pub(super) const BEAUTIFY_LABEL: &str = "Beautify";
const NONE_TEXT: &str = "This request has no body.";

pub fn show(
    ui: &mut Ui,
    open: &mut RequestTab,
    hints: &VariableHints,
    room: &Room,
    actions: &mut Vec<Action>,
) -> bool {
    let draft = &mut open.draft;
    let changed = kind_selector(ui, draft);
    ui.add_space(ui.spacing().item_spacing.y);
    changed
        | match draft.body.kind {
            BodyKind::None => none_text(ui),
            BodyKind::Raw => raw_editor(ui, &mut draft.body, hints, room),
            BodyKind::Urlencoded => {
                KeyValueTable::new(&mut draft.body.urlencoded, hints, URLENCODED_SALT).show(ui)
            }
            BodyKind::FormData => form_editor(ui, &mut draft.body, open.id, hints, actions),
            BodyKind::File => file_editor(ui, &mut draft.body, open.id, hints, actions),
            BodyKind::GraphQl => graphql::show(
                ui,
                &mut draft.body,
                &mut open.schema,
                open.id,
                hints,
                room,
                actions,
            ),
            BodyKind::Soap => soap_editor(ui, draft, hints, room),
            BodyKind::Protobuf | BodyKind::Grpc => protobuf::show(
                ui,
                &mut draft.body,
                &mut open.proto_schema,
                open.id,
                hints,
                room,
                actions,
            ),
        }
}

fn kind_selector(ui: &mut Ui, draft: &mut RequestDraft) -> bool {
    let mut chosen = draft.body.kind;
    ui.horizontal_wrapped(|ui| {
        for kind in BodyKind::ALL {
            ui.selectable_value(&mut chosen, kind, kind.label());
        }
    });
    let changed = chosen != draft.body.kind;
    if changed {
        draft.body.switch_to(chosen);
    }
    changed
}

fn none_text(ui: &mut Ui) -> bool {
    ui.weak(NONE_TEXT);
    false
}

fn raw_editor(ui: &mut Ui, body: &mut BodyDraft, hints: &VariableHints, room: &Room) -> bool {
    let before = body.language;
    let beautified = ui
        .horizontal(|ui| {
            ComboBox::from_id_salt(LANGUAGE_SALT)
                .selected_text(body.language.label())
                .show_ui(ui, |ui| {
                    for language in RawLanguage::ALL {
                        ui.selectable_value(&mut body.language, language, language.label());
                    }
                });
            let beautified =
                body.can_beautify() && ui.button(BEAUTIFY_LABEL).clicked() && body.beautify();
            if body.expects_json() {
                json_problem::show(ui, &body.raw);
            }
            beautified
        })
        .inner;
    let language_changed = body.language != before;
    let height = room.left(ui);
    let format = body.raw_language().format();
    let edited = CodeEditor::new(&mut body.raw, hints, RAW_SALT, height)
        .format(format)
        .show(ui);
    language_changed | beautified | edited
}

fn soap_editor(ui: &mut Ui, draft: &mut RequestDraft, hints: &VariableHints, room: &Room) -> bool {
    let body = &mut draft.body;
    let mut changed = ui
        .horizontal(|ui| {
            let current = body.soap_version();
            let mut converted = false;
            for version in SoapVersion::ALL {
                if ui
                    .selectable_label(current == Some(version), version.label())
                    .clicked()
                {
                    converted |= body.use_soap_version(version);
                }
            }
            let beautified = ui.button(BEAUTIFY_LABEL).clicked() && body.beautify();
            converted | beautified
        })
        .inner;
    changed |= soap_action_field(ui, draft, hints);
    let format = draft.body.raw_language().format();
    let height = room.left(ui);
    changed
        | CodeEditor::new(&mut draft.body.raw, hints, RAW_SALT, height)
            .format(format)
            .show(ui)
}

fn soap_action_field(ui: &mut Ui, draft: &mut RequestDraft, hints: &VariableHints) -> bool {
    let mut action = draft.soap_action().to_string();
    let changed = ui
        .horizontal(|ui| {
            ui.label(SOAP_ACTION_HEADER);
            VariableTextEdit::new(&mut action, hints)
                .hint_text(SOAP_ACTION_HINT)
                .desired_width(SOAP_ACTION_WIDTH)
                .id(ui.id().with(SOAP_ACTION_SALT))
                .show(ui)
                .changed()
        })
        .inner;
    if changed {
        draft.set_soap_action(&action);
    }
    changed
}

fn form_editor(
    ui: &mut Ui,
    body: &mut BodyDraft,
    tab: TabId,
    hints: &VariableHints,
    actions: &mut Vec<Action>,
) -> bool {
    let mut chosen = None;
    let changed = KeyValueTable::new(&mut body.formdata, hints, FORMDATA_SALT)
        .with_files(&mut chosen)
        .show(ui);
    actions.extend(chosen.map(|index| {
        Action::ChooseRequestFile(RequestFile {
            tab,
            slot: FileSlot::FormRow(index),
        })
    }));
    changed
}

fn file_editor(
    ui: &mut Ui,
    body: &mut BodyDraft,
    tab: TabId,
    hints: &VariableHints,
    actions: &mut Vec<Action>,
) -> bool {
    let id = ui.id().with(FILE_SALT);
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        if ui.button(CHOOSE_FILE_LABEL).clicked() {
            actions.push(Action::ChooseRequestFile(RequestFile {
                tab,
                slot: FileSlot::WholeBody,
            }));
        }
        VariableTextEdit::new(&mut body.file_path, hints)
            .hint_text(FILE_HINT)
            .desired_width(ui.available_width())
            .id(id)
            .show(ui)
            .changed()
    })
    .inner
}
