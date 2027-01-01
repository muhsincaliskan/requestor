use std::future::Future;
use std::pin::pin;
use std::time::{Duration, Instant};

use http_body_util::BodyExt;
use reqwest::header::HeaderMap;
use reqwest::{Body, Client, Response};
use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;

use super::reading::{response_head, shown_headers, ReadWatch};
use super::timing::MeasuredClient;
use super::{StreamProgress, TransportError};
use crate::grpc::{GrpcCall, GrpcReplyError, ReplyReader};
use crate::prepared::PreparedRequest;
use crate::response::{HttpResponse, ResponseTiming};

const WATCH_INTERVAL: Duration = Duration::from_millis(50);

type OnStream<'s> = &'s mut dyn FnMut(StreamProgress<'_>);

pub(super) struct GrpcExchange<'a> {
    pub(super) client: &'a MeasuredClient<Client>,
    pub(super) call: GrpcCall,
    pub(super) limit: usize,
    pub(super) started: Instant,
    pub(super) watch: ReadWatch<'a>,
}

struct Reply<'c> {
    content: Content<'c>,
    received: usize,
    limit: usize,
    truncated: bool,
    trailers: Option<HeaderMap>,
}

enum Content<'c> {
    Messages(ReplyReader<'c>),
    Other(Vec<u8>),
}

impl From<GrpcReplyError> for TransportError {
    fn from(error: GrpcReplyError) -> Self {
        TransportError::UnreadableReply(error.to_string())
    }
}

impl GrpcExchange<'_> {
    pub(super) fn run(
        &self,
        request: PreparedRequest,
        on_stream: OnStream<'_>,
    ) -> Result<HttpResponse, TransportError> {
        runtime()?.block_on(self.exchange(request, on_stream))
    }

    async fn exchange(
        &self,
        request: PreparedRequest,
        on_stream: OnStream<'_>,
    ) -> Result<HttpResponse, TransportError> {
        let (response, timing) = self.sent(request).await?;
        let (parts, body) = http::Response::<Body>::from(response).into_parts();
        let mut head = response_head(parts.status, parts.version, &parts.headers, timing);
        let mut reply = Reply::to(&self.call, &head, self.limit);
        if self.call.streams_replies() && head.is_grpc() {
            on_stream(StreamProgress::Opened(&head));
        }
        match self.receive(body, &mut reply, on_stream).await {
            Err(TransportError::Timeout) if reply.can_stop_early() => {
                head.stop_at_deadline();
            }
            ending => ending?,
        }
        head.headers
            .extend(reply.trailers.iter().flat_map(shown_headers));
        head.truncated = reply.truncated;
        head.body = reply.content.into_body();
        head.elapsed = self.started.elapsed();
        head.timing = Some(timing.completed_in(head.elapsed));
        Ok(head)
    }

    async fn sent(
        &self,
        request: PreparedRequest,
    ) -> Result<(Response, ResponseTiming), TransportError> {
        let mut builder = self.client.client.post(&request.url);
        for header in &request.headers {
            builder = builder.header(&header.name, &header.value);
        }
        let sending = builder.body(request.body.unwrap_or_default()).send();
        let measurement = self.client.measure(self.started);
        let response = self
            .watched(sending)
            .await?
            .map_err(TransportError::from_reqwest)?;
        Ok((response, measurement.received_headers(Instant::now())))
    }

    async fn receive(
        &self,
        mut body: Body,
        reply: &mut Reply<'_>,
        on_stream: OnStream<'_>,
    ) -> Result<(), TransportError> {
        while let Some(frame) = self.watched(body.frame()).await? {
            match frame.map_err(TransportError::from_reqwest)?.into_data() {
                Ok(data) => reply.accept(&data, on_stream)?,
                Err(frame) => reply.trailers = frame.into_trailers().ok(),
            }
            if reply.truncated {
                break;
            }
        }
        Ok(())
    }

    async fn watched<T>(&self, operation: impl Future<Output = T>) -> Result<T, TransportError> {
        let mut operation = pin!(operation);
        loop {
            self.watch.check()?;
            if let Ok(finished) = timeout(WATCH_INTERVAL, operation.as_mut()).await {
                return Ok(finished);
            }
        }
    }
}

impl<'c> Reply<'c> {
    fn to(call: &'c GrpcCall, head: &HttpResponse, limit: usize) -> Self {
        Reply {
            content: match head.is_grpc() {
                true => Content::Messages(ReplyReader::of(call)),
                false => Content::Other(Vec::new()),
            },
            received: 0,
            limit,
            truncated: false,
            trailers: None,
        }
    }

    fn accept(&mut self, data: &[u8], on_stream: OnStream<'_>) -> Result<(), TransportError> {
        let taken = data.len().min(self.limit - self.received);
        self.received += taken;
        self.truncated = taken < data.len();
        match &mut self.content {
            Content::Other(body) => body.extend_from_slice(&data[..taken]),
            Content::Messages(reader) => reader.accept(&data[..taken], &mut |message| {
                on_stream(StreamProgress::Message(message));
            })?,
        }
        Ok(())
    }

    fn can_stop_early(&self) -> bool {
        matches!(&self.content, Content::Messages(reader) if reader.has_messages())
    }
}

impl Content<'_> {
    fn into_body(self) -> Vec<u8> {
        match self {
            Content::Messages(reader) => reader.into_body(),
            Content::Other(body) => body,
        }
    }
}

fn runtime() -> Result<Runtime, TransportError> {
    Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| TransportError::Other(error.to_string()))
}
