pub const JSON: &str = "application/json";
pub const XML: &str = "application/xml";
pub const SOAP_1_1: &str = "text/xml; charset=utf-8";
pub const SOAP_1_2: &str = "application/soap+xml; charset=utf-8";
pub const HTML: &str = "text/html";
pub const JAVASCRIPT: &str = "application/javascript";
pub const PLAIN_TEXT: &str = "text/plain";
pub const OCTET_STREAM: &str = "application/octet-stream";
pub const PROTOBUF: &str = "application/x-protobuf";
pub const GRPC: &str = "application/grpc";
pub const FORM_URLENCODED: &str = "application/x-www-form-urlencoded";
pub const MULTIPART_PREFIX: &str = "multipart/";
pub const MULTIPART_FORM_DATA: &str = "multipart/form-data";
pub const BOUNDARY_PARAMETER: &str = "boundary";

const PROTOBUF_TYPES: [&str; 4] = [
    PROTOBUF,
    "application/protobuf",
    "application/x-google-protobuf",
    "application/vnd.google.protobuf",
];
const SUFFIX_SEPARATOR: char = '+';
const PARAMETER_SEPARATOR: char = ';';
const VALUE_SEPARATOR: char = '=';
const VALUE_QUOTE: char = '"';

pub fn segments(text: &str) -> impl Iterator<Item = &str> {
    text.split(PARAMETER_SEPARATOR)
}

pub fn base(content_type: &str) -> &str {
    segments(content_type).next().unwrap_or(content_type).trim()
}

pub fn is_protobuf(content_type: &str) -> bool {
    let declared = base(content_type);
    PROTOBUF_TYPES
        .iter()
        .any(|kind| declared.eq_ignore_ascii_case(kind))
}

pub fn is_grpc(content_type: &str) -> bool {
    base(content_type)
        .split(SUFFIX_SEPARATOR)
        .next()
        .is_some_and(|kind| kind.eq_ignore_ascii_case(GRPC))
}

pub fn parameter<'a>(content_type: &'a str, name: &str) -> Option<&'a str> {
    segments(content_type).skip(1).find_map(|segment| {
        let (key, value) = segment.split_once(VALUE_SEPARATOR)?;
        key.trim()
            .eq_ignore_ascii_case(name)
            .then(|| value.trim().trim_matches(VALUE_QUOTE))
    })
}

#[cfg(test)]
mod tests {
    use super::{base, is_protobuf, parameter};

    #[test]
    fn base_drops_parameters() {
        assert_eq!(base("application/json; charset=utf-8"), "application/json");
        assert_eq!(base("text/plain"), "text/plain");
    }

    #[test]
    fn protobuf_is_known_under_its_common_names() {
        for content_type in [
            "application/x-protobuf",
            "Application/Protobuf; messageType=\"shop.Order\"",
            "application/vnd.google.protobuf",
        ] {
            assert!(is_protobuf(content_type), "{content_type}");
        }
        assert!(!is_protobuf("application/json"));
        assert!(!is_protobuf("application/x-protobuffer"));
    }

    #[test]
    fn parameter_finds_a_named_value() {
        let content_type = "multipart/form-data; Boundary=\"abc\"; charset=utf-8";
        assert_eq!(parameter(content_type, "boundary"), Some("abc"));
        assert_eq!(parameter(content_type, "charset"), Some("utf-8"));
        assert_eq!(parameter("text/plain", "charset"), None);
    }
}
