mod session;

use requestor_core::collection::{Item, Request};
use requestor_core::draft::{FileSlot, KeyValueRow, RequestDraft, ScriptsDraft};
use requestor_core::history::HistoryEntry;
use requestor_core::script::ScriptReport;
use requestor_core::settings::RequestOverrides;

use super::exchange::Exchange;
use super::proto_schema::ProtoSchemaView;
use super::schema_view::SchemaView;
use super::script_pane::ScriptPane;
use super::sections::{EditorSection, ResponseSection};
use crate::response::BodyPresentation;

pub const UNTITLED_REQUEST: &str = "Untitled request";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemBinding {
    pub collection_id: String,
    pub item_id: String,
}

pub struct RequestTab {
    pub id: TabId,
    pub binding: Option<ItemBinding>,
    pub source: Option<ItemBinding>,
    pub draft: RequestDraft,
    pub unsaved: bool,
    pub edited_at: Option<f64>,
    pub exchange: Exchange,
    pub(super) body_presentation: Option<BodyPresentation>,
    pub editor_section: EditorSection,
    pub response_section: ResponseSection,
    pub message_draft: String,
    pub schema: SchemaView,
    pub proto_schema: ProtoSchemaView,
    pub script_pane: ScriptPane,
    pub header_bulk: Option<String>,
    pub focuses_url: bool,
    pub(super) before_report: Option<ScriptReport>,
    pub(super) undefined_when_sent: Vec<String>,
}

impl ItemBinding {
    pub fn new(collection_id: impl Into<String>, item_id: impl Into<String>) -> Self {
        ItemBinding {
            collection_id: collection_id.into(),
            item_id: item_id.into(),
        }
    }

    pub fn points_at(&self, collection_id: &str, item_id: &str) -> bool {
        self.collection_id == collection_id && self.item_id == item_id
    }
}

impl RequestTab {
    pub fn scratch(id: TabId) -> Self {
        RequestTab {
            focuses_url: true,
            ..RequestTab::with_draft(id, None, RequestDraft::blank(UNTITLED_REQUEST), true)
        }
    }

    pub fn for_request(id: TabId, name: &str, request: &Request) -> Self {
        RequestTab::with_draft(id, None, RequestDraft::from_request(name, request), true)
    }

    pub fn adopt_pasted_curl(&mut self, pasted: &str) -> bool {
        if !self.draft.adopt_pasted_curl(pasted) {
            return false;
        }
        if let Some(text) = &mut self.header_bulk {
            *text = KeyValueRow::bulk_text(&self.draft.headers);
        }
        true
    }

    pub fn for_item(id: TabId, binding: ItemBinding, item: &Item) -> Option<Self> {
        let request = item.full_request()?;
        let draft = RequestDraft::from_request(item.display_name(), &request)
            .with_saved_scripts(ScriptsDraft::from_events(item.event.as_ref()))
            .with_saved_overrides(RequestOverrides::from_extra(&item.extra));
        Some(RequestTab::with_draft(id, Some(binding), draft, false))
    }

    pub(super) fn attach_file(&mut self, slot: FileSlot, path: String) -> bool {
        let attached = self.draft.body.attach_file(slot, path);
        if slot == FileSlot::ProtoSchema {
            self.proto_schema
                .reload(&self.draft.body.protobuf.schema_path);
            if let Some(schema) = self.proto_schema.usable() {
                self.draft.body.adopt_proto_schema(schema);
            }
        }
        attached
    }

    pub fn scope(&self) -> Option<&ItemBinding> {
        self.binding.as_ref().or(self.source.as_ref())
    }

    pub fn history_entry(&self) -> HistoryEntry {
        let entry = HistoryEntry::new(self.draft.name.as_str(), self.draft.to_request());
        match self.scope() {
            Some(scope) => entry.sent_from(&scope.collection_id, &scope.item_id),
            None => entry,
        }
    }

    pub fn mark_edited(&mut self, now: f64) {
        self.unsaved = true;
        self.edited_at = Some(now);
    }

    pub fn mark_saved(&mut self) {
        self.unsaved = false;
        self.edited_at = None;
    }

    pub fn is_due_for_autosave(&self, now: f64, quiet_seconds: f64) -> bool {
        self.unsaved
            && self.binding.is_some()
            && self
                .edited_at
                .is_some_and(|edited| now - edited >= quiet_seconds)
    }

    pub fn awaits_manual_save(&self, autosave: bool) -> bool {
        self.unsaved && !(autosave && self.binding.is_some())
    }

    pub fn is_bound_to(&self, collection_id: &str, item_id: &str) -> bool {
        self.binding
            .as_ref()
            .is_some_and(|bound| bound.points_at(collection_id, item_id))
    }

    pub fn is_sending(&self) -> bool {
        matches!(self.exchange, Exchange::Sending { .. })
    }

    pub fn is_waiting_for(&self, job: u64) -> bool {
        matches!(self.exchange, Exchange::Sending { job: current, .. } if current == job)
    }

    pub fn is_connected(&self) -> bool {
        matches!(&self.exchange, Exchange::Socket(session) if session.is_live())
    }

    pub fn abandon_send(&mut self) -> Option<u64> {
        self.exchange.abandon()
    }

    pub(super) fn remember_body_presentation(&mut self) {
        if let Some(view) = self.exchange.shown_response_mut() {
            self.body_presentation = Some(view.take_presentation());
        }
    }

    pub fn release_display(&mut self) {
        if let Some(view) = self.exchange.shown_response_mut() {
            view.release_display();
        }
    }

    fn with_draft(
        id: TabId,
        binding: Option<ItemBinding>,
        draft: RequestDraft,
        unsaved: bool,
    ) -> Self {
        RequestTab {
            id,
            binding,
            source: None,
            draft,
            unsaved,
            edited_at: None,
            exchange: Exchange::Idle,
            body_presentation: None,
            editor_section: EditorSection::default(),
            response_section: ResponseSection::default(),
            message_draft: String::new(),
            schema: SchemaView::default(),
            proto_schema: ProtoSchemaView::default(),
            script_pane: ScriptPane::default(),
            header_bulk: None,
            focuses_url: false,
            before_report: None,
            undefined_when_sent: Vec::new(),
        }
    }
}
