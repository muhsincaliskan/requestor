use std::error::Error;
use std::fmt;

mod socket;

const TLS_MARKERS: [&str; 2] = ["certificate", "tls"];
const DNS_MARKER: &str = "dns error";
const TUNNEL_MARKER: &str = "tunnel error";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    InvalidSettings(String),
    InvalidRequest(String),
    Timeout,
    Cancelled,
    HostNotFound(String),
    ConnectionRefused(String),
    ConnectionFailed(String),
    Proxy(String),
    Tls(String),
    TooManyRedirects,
    NotUpgraded(String),
    UnreadableReply(String),
    Other(String),
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::InvalidSettings(reason) => {
                write!(formatter, "invalid settings: {reason}")
            }
            TransportError::InvalidRequest(reason) => {
                write!(formatter, "invalid request: {reason}")
            }
            TransportError::Timeout => write!(formatter, "the request timed out"),
            TransportError::Cancelled => write!(formatter, "the request was cancelled"),
            TransportError::HostNotFound(reason)
            | TransportError::ConnectionRefused(reason)
            | TransportError::ConnectionFailed(reason) => {
                write!(formatter, "connection failed: {reason}")
            }
            TransportError::Proxy(reason) => write!(formatter, "proxy error: {reason}"),
            TransportError::Tls(reason) => write!(formatter, "TLS error: {reason}"),
            TransportError::TooManyRedirects => write!(formatter, "too many redirects"),
            TransportError::NotUpgraded(reason)
            | TransportError::UnreadableReply(reason)
            | TransportError::Other(reason) => {
                write!(formatter, "{reason}")
            }
        }
    }
}

impl Error for TransportError {}

impl TransportError {
    pub(super) fn from_reqwest(error: reqwest::Error) -> Self {
        let error = error.without_url();
        let chain = error_chain(&error);
        if error.is_timeout() {
            TransportError::Timeout
        } else if error.is_redirect() {
            TransportError::TooManyRedirects
        } else if error.is_builder() {
            TransportError::InvalidRequest(chain)
        } else if chain.contains(TUNNEL_MARKER) {
            TransportError::Proxy(chain)
        } else if looks_like_tls(&chain) {
            TransportError::Tls(chain)
        } else if error.is_connect() {
            TransportError::from_failed_connection(&error, chain)
        } else {
            TransportError::Other(chain)
        }
    }

    pub(super) fn through_proxy_if(self, proxied: bool) -> Self {
        match self {
            TransportError::HostNotFound(reason)
            | TransportError::ConnectionRefused(reason)
            | TransportError::ConnectionFailed(reason)
                if proxied =>
            {
                TransportError::Proxy(reason)
            }
            other => other,
        }
    }

    fn from_failed_connection(error: &(dyn Error + 'static), chain: String) -> Self {
        if chain.contains(DNS_MARKER) {
            TransportError::HostNotFound(chain)
        } else if is_refused(error) {
            TransportError::ConnectionRefused(chain)
        } else {
            TransportError::ConnectionFailed(chain)
        }
    }

    pub(super) fn from_io(error: &std::io::Error) -> Self {
        let wrapped_timeout = error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<reqwest::Error>())
            .is_some_and(reqwest::Error::is_timeout);
        if wrapped_timeout || error.kind() == std::io::ErrorKind::TimedOut {
            TransportError::Timeout
        } else {
            TransportError::Other(error.to_string())
        }
    }
}

fn error_chain(error: &dyn Error) -> String {
    let mut parts = vec![error.to_string()];
    let mut source = error.source();
    while let Some(cause) = source {
        parts.push(cause.to_string());
        source = cause.source();
    }
    parts.join(": ")
}

fn is_refused(error: &(dyn Error + 'static)) -> bool {
    let refused = error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::ConnectionRefused);
    refused || error.source().is_some_and(is_refused)
}

fn looks_like_tls(chain: &str) -> bool {
    let lowered = chain.to_ascii_lowercase();
    TLS_MARKERS.iter().any(|marker| lowered.contains(marker))
}
