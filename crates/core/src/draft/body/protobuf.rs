use std::path::Path;

use super::{BodyDraft, BodyKind};
use crate::collection::ProtobufSource;
use crate::protobuf::ProtoSchema;
use crate::variables::placeholder_names;

impl BodyDraft {
    pub fn adopt_proto_schema(&mut self, schema: &ProtoSchema) {
        let names = schema.message_names();
        if names.contains(&self.protobuf.message) {
            return;
        }
        match names {
            [only] => self.choose_proto_message(schema, only),
            _ => self.protobuf.message.clear(),
        }
    }

    pub fn choose_proto_message(&mut self, schema: &ProtoSchema, message: &str) {
        let is_untouched = self.raw.trim().is_empty()
            || self.inserted_sample.as_ref() == Some(&self.raw)
            || sample_text(schema, &self.protobuf.message).as_ref() == Some(&self.raw);
        self.protobuf.message = message.to_string();
        if is_untouched {
            self.insert_proto_sample(schema);
        }
    }

    pub fn insert_proto_sample(&mut self, schema: &ProtoSchema) -> bool {
        let Some(sample) = sample_text(schema, &self.protobuf.message) else {
            return false;
        };
        self.inserted_sample = Some(sample.clone());
        self.raw = sample;
        true
    }

    pub fn proto_file(&self) -> Option<&Path> {
        let path = self.protobuf.schema_path.as_str();
        (self.kind == BodyKind::Protobuf && !path.is_empty()).then(|| Path::new(path))
    }

    pub fn has_placeholders(&self) -> bool {
        !placeholder_names(&self.raw).is_empty()
    }

    pub(super) fn stored_protobuf(&self) -> Option<&ProtobufSource> {
        let is_kept = match self.kind {
            BodyKind::Protobuf => true,
            BodyKind::Raw | BodyKind::Soap => false,
            _ => self.protobuf != ProtobufSource::default(),
        };
        is_kept.then_some(&self.protobuf)
    }
}

fn sample_text(schema: &ProtoSchema, message: &str) -> Option<String> {
    schema.sample(message).map(|sample| sample.to_text(true))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::collection::{Body, ProtobufSource};
    use crate::draft::{BodyDraft, BodyKind, FileSlot};
    use crate::protobuf::ProtoSchema;

    const CUSTOMER: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/protobuf/customer.proto"
    );
    const ADDRESS: &str = "shop.v1.Customer.Address";
    const ADDRESS_SAMPLE: &str = "{\n  \"city\": \"\",\n  \"line\": \"\"\n}";

    fn schema() -> ProtoSchema {
        ProtoSchema::load(Path::new(CUSTOMER)).unwrap()
    }

    fn address_draft() -> BodyDraft {
        let mut draft = BodyDraft::default();
        draft.switch_to(BodyKind::Protobuf);
        draft.attach_file(FileSlot::ProtoSchema, CUSTOMER.to_string());
        draft.choose_proto_message(&schema(), ADDRESS);
        draft
    }

    #[test]
    fn protobuf_bodies_are_saved_as_raw_json_and_reopen_as_protobuf() {
        let draft = address_draft();
        let body = draft.to_body().unwrap();
        let stored = serde_json::to_value(&body).unwrap();
        assert_eq!(stored["mode"], "raw");
        assert_eq!(stored["raw"], ADDRESS_SAMPLE);
        assert_eq!(stored["options"]["raw"]["language"], "json");
        assert_eq!(stored["protobuf"]["src"], CUSTOMER);
        assert_eq!(stored["protobuf"]["message"], ADDRESS);
        let reopened = BodyDraft::from_body(Some(&body));
        assert_eq!(reopened.kind, BodyKind::Protobuf);
        assert_eq!(reopened.protobuf, draft.protobuf);
        assert_eq!(reopened.to_body(), Some(body));
    }

    #[test]
    fn the_schema_is_dropped_by_raw_and_kept_by_the_other_kinds() {
        let mut draft = address_draft();
        for (kind, is_kept) in [
            (BodyKind::None, true),
            (BodyKind::FormData, true),
            (BodyKind::Raw, false),
        ] {
            draft.kind = kind;
            let body = draft.to_body().unwrap();
            let reopened = BodyDraft::from_body(Some(&body));
            assert_eq!(reopened.kind, kind);
            let is_default = reopened.protobuf == ProtobufSource::default();
            assert_eq!(is_default, !is_kept, "{kind:?}");
        }
    }

    #[test]
    fn a_foreign_protobuf_entry_is_left_alone() {
        for entry in ["7", r#"{"x":1}"#, r#"{"src":5,"message":""}"#] {
            let text = format!(
                r#"{{"mode":"raw","raw":"x","options":{{"raw":{{"language":"text"}}}},"protobuf":{entry}}}"#
            );
            let body: Body = serde_json::from_str(&text).unwrap();
            let draft = BodyDraft::from_body(Some(&body));
            assert_eq!(draft.kind, BodyKind::Raw);
            assert_eq!(draft.to_body(), Some(body));
        }
    }

    #[test]
    fn samples_replace_only_untouched_text() {
        let mut draft = address_draft();
        assert_eq!(draft.raw, ADDRESS_SAMPLE);
        draft.choose_proto_message(&schema(), "shop.v1.Customer");
        assert!(draft.raw.contains("fullName"));
        draft.raw = "{\"id\": {{id}}}".to_string();
        draft.choose_proto_message(&schema(), ADDRESS);
        assert_eq!(draft.raw, "{\"id\": {{id}}}");
        assert!(draft.insert_proto_sample(&schema()));
        assert_eq!(draft.raw, ADDRESS_SAMPLE);
    }

    #[test]
    fn a_new_schema_keeps_the_message_it_also_defines() {
        let mut draft = address_draft();
        draft.adopt_proto_schema(&schema());
        assert_eq!(draft.protobuf.message, ADDRESS);
        draft.protobuf.message = "shop.v1.Gone".to_string();
        draft.adopt_proto_schema(&schema());
        assert_eq!(draft.protobuf.message, "");
        draft.choose_proto_message(&schema(), "shop.v1.Customer");
        assert!(draft.raw.contains("fullName"));
    }
}
