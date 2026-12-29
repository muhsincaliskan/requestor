mod buffer;
mod comparison;
mod file;
mod folding;
mod inspection;
mod json_value;
mod lookup;
mod presentation;
mod search;
mod selection;
mod word;

pub use buffer::{ResponseBuffer, BYTES_PER_MEGABYTE};
pub use comparison::{ChangesUnavailable, ComparisonBase};
pub use file::ResponseFile;
pub use inspection::{BodyLayout, JsonInspection, JsonTreeView};

pub use folding::BodyFolds;
pub use presentation::BodyPresentation;
pub use search::BodySearch;
pub use selection::BodySelection;

use std::time::Duration;

use requestor_core::event_stream::EventLog;
use requestor_core::header::Header;
use requestor_core::response::{HttpResponse, ResponseFormat, ResponseTiming, StatusClass};
use requestor_core::script::ScriptReport;
use requestor_core::text_diff::LineDiff;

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
    layout: BodyLayout,
    inspection: JsonInspection,
    body: Vec<u8>,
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
            layout: BodyLayout::Pretty,
            inspection: JsonInspection::default(),
            body: response.body,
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
        StatusClass::of(self.status)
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

    pub fn is_inspectable(&self) -> bool {
        self.format == ResponseFormat::Json
    }

    pub fn inspection(&self) -> &JsonInspection {
        &self.inspection
    }

    pub fn set_filter(&mut self, text: String) {
        if self.inspection.set_filter(text) {
            self.forget_display();
        }
    }

    pub fn filter_result_count(&mut self) -> Option<usize> {
        self.inspection.result_count(&self.body)
    }

    pub fn json_tree(&mut self) -> Option<JsonTreeView<'_>> {
        self.inspection.tree(&self.body)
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
        let pretty = self.layout.is_pretty();
        if self.is_inspectable() && self.inspection.is_filtering() {
            if let Some(text) = self.inspection.filtered_text(&self.body, pretty) {
                return text;
            }
        }
        match self.format {
            ResponseFormat::Binary => BINARY_NOTICE.to_string(),
            format if pretty && format.has_layout() => {
                format.laid_out(&String::from_utf8_lossy(&self.body))
            }
            _ => String::from_utf8_lossy(&self.body).into_owned(),
        }
    }
}

#[cfg(test)]
mod tests;
