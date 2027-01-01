use requestor_core::error::CoreError;
use requestor_core::script::Verdict;
use requestor_core::transport::TransportError;

const SCRIPT_SKIPPED: &str = "The request was skipped";
const SCRIPT_HELD: &str = "The request was not sent";
const SCRIPT_STOPPED: &str = "The before request script stopped";
const NOT_PREPARED: &str = "The request could not be prepared";
const CERTIFICATE_REJECTED: &str =
    "The server's certificate may be expired, self-signed or made for another address.";
const SKIP_VERIFICATION: &str =
    "If you trust the server, turn off SSL certificate verification in the request's Settings.";
const NOT_STARTED: &str = "The request could not be started";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendFailure {
    pub headline: String,
    pub advice: String,
    pub detail: Option<String>,
}

impl SendFailure {
    pub fn new(headline: &str, advice: impl Into<String>) -> Self {
        SendFailure {
            headline: headline.to_string(),
            advice: advice.into(),
            detail: None,
        }
    }

    pub fn from_verdict(verdict: &Verdict) -> Option<Self> {
        let headline = match verdict {
            Verdict::Send => return None,
            Verdict::Skipped(_) => SCRIPT_SKIPPED,
            Verdict::Failed { .. } => SCRIPT_STOPPED,
            Verdict::Held(_) => SCRIPT_HELD,
        };
        Some(SendFailure::new(headline, verdict.reason()?))
    }

    pub fn from_socket(error: TransportError) -> Self {
        let certificate_rejected = matches!(error, TransportError::Tls(_));
        let failure = SendFailure::from(error);
        if certificate_rejected {
            SendFailure {
                advice: CERTIFICATE_REJECTED.to_string(),
                ..failure
            }
        } else {
            failure
        }
    }

    pub fn reason(&self) -> &str {
        self.detail.as_deref().unwrap_or(&self.advice)
    }

    fn with_detail(mut self, detail: &str) -> Self {
        self.detail = Some(detail.to_string());
        self
    }
}

impl From<TransportError> for SendFailure {
    fn from(error: TransportError) -> Self {
        match &error {
            TransportError::HostNotFound(reason) => SendFailure::new(
                "Could not find the server",
                "Check the address for typos, and your internet or VPN connection.",
            )
            .with_detail(reason),
            TransportError::ConnectionRefused(reason) => SendFailure::new(
                "The server refused the connection",
                "Check that the server is running and that the port is right.",
            )
            .with_detail(reason),
            TransportError::ConnectionFailed(reason) => SendFailure::new(
                "Could not connect to the server",
                "Check the address, and your internet or VPN connection.",
            )
            .with_detail(reason),
            TransportError::Proxy(reason) => SendFailure::new(
                "Could not connect through the proxy",
                "Check the proxy address, user name and password in Settings.",
            )
            .with_detail(reason),
            TransportError::Tls(reason) => SendFailure::new(
                "Could not make a secure connection",
                format!("{CERTIFICATE_REJECTED} {SKIP_VERIFICATION}"),
            )
            .with_detail(reason),
            TransportError::Timeout => SendFailure::new(
                "The server took too long to answer",
                "Try again, or raise the timeouts in Settings.",
            ),
            TransportError::TooManyRedirects => SendFailure::new(
                "The server redirected too many times",
                "Raise the maximum redirects in the request's Settings, or turn redirects off to see the first answer.",
            ),
            TransportError::InvalidRequest(reason) => SendFailure::new(
                NOT_PREPARED,
                "Check the address and the headers.",
            )
            .with_detail(reason),
            TransportError::InvalidSettings(reason) => {
                SendFailure::new("A setting stopped the request", reason)
            }
            TransportError::NotUpgraded(reason) => {
                SendFailure::new("The server did not open a WebSocket", reason)
            }
            TransportError::UnreadableReply(reason) => SendFailure::new(
                "The gRPC reply could not be read",
                "Check that the .proto file is the one the server uses.",
            )
            .with_detail(reason),
            TransportError::Other(reason) => SendFailure::new(
                "The connection was interrupted",
                "The server closed the connection or sent something that could not be read. Try again.",
            )
            .with_detail(reason),
            TransportError::Cancelled => SendFailure::new("The request was cancelled", ""),
        }
    }
}

impl From<CoreError> for SendFailure {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::MissingUrl => SendFailure::new(
                "The request has no address",
                "Type a URL next to the method, then send it again.",
            ),
            other => SendFailure::new(NOT_PREPARED, other.to_string()),
        }
    }
}

impl From<std::io::Error> for SendFailure {
    fn from(error: std::io::Error) -> Self {
        SendFailure::new(NOT_STARTED, error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technical_reasons_stay_out_of_the_headline_and_the_advice() {
        let reason = "client error (Connect): dns error: Name or service not known";
        let failure = SendFailure::from(TransportError::HostNotFound(reason.to_string()));
        assert_eq!(failure.headline, "Could not find the server");
        assert!(!failure.advice.contains("dns error"));
        assert_eq!(failure.detail.as_deref(), Some(reason));
    }

    #[test]
    fn a_missing_address_says_where_to_type_it() {
        let failure = SendFailure::from(CoreError::MissingUrl);
        assert_eq!(failure.headline, "The request has no address");
        assert_eq!(failure.detail, None);
    }

    #[test]
    fn sockets_are_not_told_to_turn_off_verification() {
        let rejected = || TransportError::Tls("unknown issuer".to_string());
        let request = SendFailure::from(rejected());
        assert!(request.advice.contains(SKIP_VERIFICATION));
        let socket = SendFailure::from_socket(rejected());
        assert_eq!(socket.advice, CERTIFICATE_REJECTED);
        assert_eq!(socket.reason(), "unknown issuer");
    }

    #[test]
    fn an_interrupted_connection_keeps_its_cause_as_a_detail() {
        let failure = SendFailure::from(TransportError::Other("connection reset".to_string()));
        assert!(!failure.advice.contains("connection reset"));
        assert_eq!(failure.reason(), "connection reset");
    }
}
