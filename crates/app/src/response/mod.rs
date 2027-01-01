mod buffer;
mod comparison;
mod file;
mod folding;
mod inspection;
mod json_value;
mod lookup;
mod presentation;
mod protobuf;
mod search;
mod selection;
mod word;

pub use buffer::{ResponseBuffer, BYTES_PER_MEGABYTE};
pub use comparison::{ChangesUnavailable, ComparisonBase};
pub use file::ResponseFile;
pub use inspection::{BodyLayout, JsonInspection, JsonTreeView};

pub use folding::BodyFolds;
pub use presentation::BodyPresentation;
pub use protobuf::ProtobufStage;
pub use search::BodySearch;
pub use selection::BodySelection;

use std::time::Duration;

use requestor_core::event_stream::EventLog;
use requestor_core::grpc::GrpcStatus;
use requestor_core::header::Header;
use requestor_core::response::{HttpResponse, ResponseFormat, ResponseTiming, StatusClass};
use requestor_core::script::ScriptReport;
use requestor_core::text_diff::LineDiff;

use protobuf::ProtobufBody;

const BINARY_NOTICE: &str = "Binary response body";
const SET_COOKIE: &str = "set-cookie";

pub struct BodyDisplay<'a> {
    pub buffer: &'a ResponseBuffer,
    pub search: &'a mut BodySearch,
    pub selection: &'a mut BodySelection,
    pub folds: &'a mut BodyFolds,
}

pub struct ResponseView {
    pub status: u16,
    pub reason: String,
    pub version: String,
    pub elapsed: Duration,
    pub timing: Option<ResponseTiming>,
    pub headers: Vec<Header>,
    pub format: ResponseFormat,
    pub truncated: bool,
    pub report: Option<ScriptReport>,
    pub grpc: Option<GrpcStatus>,
    status_class: StatusClass,
    layout: BodyLayout,
    inspection: JsonInspection,
    body: Vec<u8>,
    is_protobuf: bool,
    protobuf: ProtobufBody,
    body_dropped: bool,
    display: Option<ResponseBuffer>,
    search: BodySearch,
    selection: BodySelection,
    folds: BodyFolds,
    previous: Option<ComparisonBase>,
    changes: Option<Result<LineDiff, ChangesUnavailable>>,
    events: Option<EventLog>,
}

impl ResponseView {
    pub fn from_response(response: HttpResponse, detect_format: bool) -> Self {
        let format = if detect_format {
            response.format()
        } else {
            ResponseFormat::Text
        };
        let events = response
            .is_event_stream()
            .then(|| EventLog::from_body(&response.body));
        let is_protobuf = detect_format && response.is_protobuf();
        let grpc = response.grpc_status();
        let status_class = response.status_class();
        ResponseView {
            status: response.status,
            reason: response.reason,
            version: response.version,
            elapsed: response.elapsed,
            timing: response.timing,
            headers: response.headers,
            format,
            truncated: response.truncated,
            report: None,
            grpc,
            status_class,
            layout: BodyLayout::Pretty,
            inspection: JsonInspection::default(),
            body: response.body,
            is_protobuf,
            protobuf: ProtobufBody::default(),
            body_dropped: false,
            display: None,
            search: BodySearch::default(),
            selection: BodySelection::default(),
            folds: BodyFolds::default(),
            previous: None,
            changes: None,
            events,
        }
    }

    pub fn is_storable_as_text(&self) -> bool {
        !self.truncated
            && !self.is_protobuf
            && self.format != ResponseFormat::Binary
            && std::str::from_utf8(&self.body).is_ok()
    }

    pub fn to_response(&self) -> HttpResponse {
        HttpResponse {
            status: self.status,
            reason: self.reason.clone(),
            version: self.version.clone(),
            headers: self.headers.clone(),
            body: self.body.clone(),
            truncated: self.truncated,
            elapsed: self.elapsed,
            timing: self.timing,
        }
    }

    pub fn events(&self) -> Option<&EventLog> {
        self.events.as_ref()
    }

    pub fn with_report(mut self, report: Option<ScriptReport>) -> Self {
        self.report = report;
        self
    }

    pub fn has_failed_checks(&self) -> bool {
        self.report
            .as_ref()
            .is_some_and(|report| !report.all_passed())
    }

    pub fn status_class(&self) -> StatusClass {
        self.status_class
    }

    #[cfg(test)]
    pub fn body_bytes(&self) -> &[u8] {
        &self.body
    }

    pub fn size_bytes(&self) -> usize {
        self.body.len()
    }

    pub fn layout(&self) -> BodyLayout {
        self.layout
    }

    pub fn set_layout(&mut self, layout: BodyLayout) {
        if self.layout.is_pretty() != layout.is_pretty() {
            self.forget_display();
        }
        self.layout = layout;
    }

    fn shown_body(&self) -> &[u8] {
        self.protobuf.decoded().unwrap_or(&self.body)
    }

    fn forget_display(&mut self) {
        self.display = None;
        self.search.invalidate();
        self.selection.clear();
    }

    pub fn display(&mut self) -> &ResponseBuffer {
        if self.display.is_none() {
            let buffer = ResponseBuffer::from_text(self.display_text());
            self.folds = match self.format {
                ResponseFormat::Json => BodyFolds::of_json(&buffer),
                _ => BodyFolds::flat(&buffer),
            };
            self.display = Some(buffer);
        }
        self.display
            .get_or_insert_with(|| ResponseBuffer::from_text(String::new()))
    }

    pub fn release_display(&mut self) {
        self.forget_display();
        self.inspection.release();
    }

    pub fn searched_display(&mut self) -> BodyDisplay<'_> {
        self.display();
        let buffer = self.display.as_ref().expect("display was just built");
        self.search.refresh(buffer);
        BodyDisplay {
            buffer,
            search: &mut self.search,
            selection: &mut self.selection,
            folds: &mut self.folds,
        }
    }

    #[cfg(test)]
    pub fn holds_display(&self) -> bool {
        self.display.is_some()
    }

    pub fn cookies(&self) -> impl Iterator<Item = &str> {
        self.headers
            .iter()
            .filter(|header| header.is_named(SET_COOKIE))
            .map(|header| header.value.as_str())
    }

    fn display_text(&mut self) -> String {
        let pretty = self.layout.is_pretty() || self.protobuf.decoded().is_some();
        let body = self.protobuf.decoded().unwrap_or(&self.body);
        if self.is_inspectable() && self.inspection.is_filtering() {
            if let Some(text) = self.inspection.filtered_text(body, pretty) {
                return text;
            }
        }
        match self.format {
            ResponseFormat::Binary => BINARY_NOTICE.to_string(),
            format if pretty && format.has_layout() => {
                format.laid_out(&String::from_utf8_lossy(body))
            }
            _ => String::from_utf8_lossy(body).into_owned(),
        }
    }
}

#[cfg(test)]
mod tests;
