use requestor_core::response::HttpResponse;

use super::sections::ResponseSection;
use super::stream::StreamUpdate;
use super::tab::TabId;
use super::AppState;
use crate::failure::SendFailure;

const STREAM_ENDED: &str = "The stream stopped:";

impl AppState {
    pub(super) fn stream_progress(&mut self, id: TabId, job: u64, update: StreamUpdate) {
        let has_events = matches!(&update, StreamUpdate::Opened(head) if head.is_event_stream());
        if let Some(tab) = self.tab_mut(id) {
            if tab.exchange.stream(job, update) && has_events {
                tab.response_section = ResponseSection::Events;
            }
        }
    }

    pub(super) fn finish_send(
        &mut self,
        id: TabId,
        job: u64,
        result: Result<HttpResponse, SendFailure>,
    ) {
        let result = match result {
            Err(failure) => match self.received_before(id, job) {
                Some(received) => {
                    self.warn(format!("{STREAM_ENDED} {}", failure.reason()));
                    Ok(received)
                }
                None => Err(failure),
            },
            answered => answered,
        };
        self.send_finished(id, job, result);
    }

    fn received_before(&mut self, id: TabId, job: u64) -> Option<HttpResponse> {
        let stream = self.tab_mut(id)?.exchange.take_live(job)?;
        Some(stream.into_response())
    }

    pub(super) fn cancel_send(&mut self, id: TabId) {
        if self.disconnect(id) {
            return;
        }
        let live = self.tab_mut(id).and_then(|tab| tab.exchange.stop_live());
        match live {
            Some((job, stream)) => {
                let mut response = stream.into_response();
                response.stop_by_hand();
                self.send_finished(id, job, Ok(response));
                self.abandoned_jobs.push(job);
            }
            None => self.abandon_send(id),
        }
    }
}
