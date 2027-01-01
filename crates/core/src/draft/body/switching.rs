use super::{BodyDraft, BodyKind};
use crate::soap::SoapVersion;

impl BodyDraft {
    pub fn switch_to(&mut self, kind: BodyKind) {
        self.kind = kind;
        match kind {
            BodyKind::Soap if self.raw.trim().is_empty() => {
                self.raw = SoapVersion::default().envelope("");
            }
            BodyKind::Grpc => {
                self.protobuf.method.get_or_insert_default();
            }
            _ => {}
        }
    }
}
