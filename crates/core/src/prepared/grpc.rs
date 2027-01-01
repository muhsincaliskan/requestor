use super::body::EncodedBody;
use super::{BodySource, PreparedRequest};
use crate::collection::Url;
use crate::grpc::TRANSFER_CODINGS;
use crate::header::CONTENT_TYPE;
use crate::media_type;
use crate::method::HttpMethod;

const SCHEMES: [(&str, &str); 2] = [("grpc", "http"), ("grpcs", "https")];
const SCHEME_SEPARATOR: &str = "://";
const PATH_SEPARATOR: char = '/';
const ADDRESS_ENDS: [char; 2] = ['?', '#'];

impl PreparedRequest {
    pub fn is_grpc(&self) -> bool {
        matches!(self.body_source, BodySource::Protobuf(_))
            && self.header(CONTENT_TYPE).is_some_and(media_type::is_grpc)
    }

    pub(super) fn apply_grpc(&mut self, method: &str, encoded: EncodedBody) {
        let (name, value) = TRANSFER_CODINGS;
        self.method = HttpMethod::Post;
        self.url = method_address(&self.url, method);
        self.set_header(CONTENT_TYPE, media_type::GRPC.to_string());
        self.set_header(name, value.to_string());
        self.body = Some(encoded.data);
        self.body_source = encoded.source;
        self.grpc = encoded.grpc;
    }

    pub(super) fn speaks_plain_http2(&self) -> bool {
        self.is_grpc()
            && Url::split_scheme(&self.url).is_some_and(|(scheme, _)| scheme == SCHEMES[0].1)
    }
}

fn method_address(server: &str, method: &str) -> String {
    let server = server.split(ADDRESS_ENDS).next().unwrap_or_default();
    let server = match Url::split_scheme(server) {
        Some((scheme, rest)) => {
            let scheme = SCHEMES
                .iter()
                .find(|(alias, _)| scheme.eq_ignore_ascii_case(alias))
                .map_or(scheme, |(_, known)| known);
            format!("{scheme}{SCHEME_SEPARATOR}{rest}")
        }
        None => server.to_string(),
    };
    let server = server.trim_end_matches(PATH_SEPARATOR);
    let server = server
        .strip_suffix(method)
        .map_or(server, |rest| rest.trim_end_matches(PATH_SEPARATOR));
    format!("{server}{PATH_SEPARATOR}{method}")
}

#[cfg(test)]
mod tests {
    use super::method_address;

    const METHOD: &str = "shop.v1.Customers/Get";

    #[test]
    fn the_method_follows_the_server_address() {
        let cases = [
            ("http://localhost:50051", "http://localhost:50051"),
            ("http://localhost:50051/", "http://localhost:50051"),
            ("grpc://localhost:50051", "http://localhost:50051"),
            ("grpcs://api.example.com", "https://api.example.com"),
            (
                "https://api.example.com/inner?a=1",
                "https://api.example.com/inner",
            ),
            (
                "https://api.example.com/shop.v1.Customers/Get",
                "https://api.example.com",
            ),
        ];
        for (written, server) in cases {
            assert_eq!(
                method_address(written, METHOD),
                format!("{server}/{METHOD}")
            );
        }
    }
}
