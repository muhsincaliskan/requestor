use super::ResponseFormat;
use crate::media_type;

const PROTOBUF_EXTENSION: &str = "pb";
const DECLARED_EXTENSIONS: [(&str, &str); 14] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/svg+xml", "svg"),
    ("audio/mpeg", "mp3"),
    ("video/mp4", "mp4"),
    ("text/csv", "csv"),
    (media_type::JAVASCRIPT, "js"),
    ("application/pdf", "pdf"),
    ("application/zip", "zip"),
    (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xlsx",
    ),
    (
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "docx",
    ),
    (
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "pptx",
    ),
];

impl ResponseFormat {
    pub fn file_extension(content_type: Option<&str>, body: &[u8]) -> &'static str {
        content_type
            .and_then(declared_extension)
            .unwrap_or_else(|| Self::detect(content_type, body).extension())
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Xml => "xml",
            Self::Html => "html",
            Self::Text => "txt",
            Self::Binary => "bin",
        }
    }
}

fn declared_extension(content_type: &str) -> Option<&'static str> {
    if media_type::is_protobuf(content_type) {
        return Some(PROTOBUF_EXTENSION);
    }
    let declared = media_type::base(content_type);
    DECLARED_EXTENSIONS
        .iter()
        .find(|(kind, _)| declared.eq_ignore_ascii_case(kind))
        .map(|(_, extension)| *extension)
}

#[cfg(test)]
mod tests {
    use super::ResponseFormat;

    #[test]
    fn the_declared_type_is_used_before_the_detected_format() {
        let expectations = [
            (Some("application/json; charset=utf-8"), "json"),
            (Some("application/problem+json"), "json"),
            (Some("text/xml"), "xml"),
            (Some("text/html"), "html"),
            (Some("text/plain"), "txt"),
            (Some("Image/JPEG; q=1"), "jpg"),
            (Some("image/svg+xml"), "svg"),
            (
                Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
                "xlsx",
            ),
            (Some("application/octet-stream"), "bin"),
        ];
        for (content_type, extension) in expectations {
            assert_eq!(
                ResponseFormat::file_extension(content_type, b"x"),
                extension,
                "{content_type:?}"
            );
        }
        assert_eq!(ResponseFormat::file_extension(None, b"[1]"), "json");
    }
}
