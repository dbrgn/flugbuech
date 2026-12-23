use std::{fmt::Write, io::Cursor};

use rocket::{
    http::{ContentType, Header},
    request::Request,
    response::{self, Responder, Response},
};

/// Responder that returns the `data` bytes with the `content_type` header as a
/// file download (disposition=attachment).
///
/// Browsers are told not to sniff the content type, so the file is never
/// interpreted as anything else.
pub struct FileAttachment {
    data: Vec<u8>,
    content_type: ContentType,
    filename: String,
}

impl FileAttachment {
    pub fn new(data: Vec<u8>, content_type: ContentType, filename: &str) -> Self {
        Self {
            data,
            content_type,
            filename: filename.to_owned(),
        }
    }
}

/// The `Content-Disposition` value for downloading a file with this name.
///
/// Contains an ASCII fallback for old clients plus the RFC 5987 encoded UTF-8
/// name, which current browsers prefer.
fn content_disposition(filename: &str) -> String {
    let fallback: String = filename
        .chars()
        .map(|c| match c {
            '"' | '\\' => '_',
            c if !c.is_ascii() || c.is_ascii_control() => '_',
            c => c,
        })
        .collect();
    format!(
        "attachment; filename=\"{fallback}\"; filename*=UTF-8''{}",
        percent_encode_rfc5987(filename)
    )
}

/// Percent-encode everything except RFC 5987 `attr-char`.
fn percent_encode_rfc5987(value: &str) -> String {
    value.bytes().fold(String::new(), |mut encoded, byte| {
        if byte.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            // Writing to a string never fails
            let _ = write!(encoded, "%{byte:02X}");
        }
        encoded
    })
}

#[rocket::async_trait]
impl<'r> Responder<'r, 'static> for FileAttachment {
    fn respond_to(self, _: &'r Request<'_>) -> response::Result<'static> {
        Response::build()
            .header(self.content_type)
            .header(Header::new(
                "Content-Disposition",
                content_disposition(&self.filename),
            ))
            .header(Header::new("X-Content-Type-Options", "nosniff"))
            .sized_body(self.data.len(), Cursor::new(self.data))
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_disposition_ascii() {
        assert_eq!(
            content_disposition("flight12.igc"),
            "attachment; filename=\"flight12.igc\"; filename*=UTF-8''flight12.igc"
        );
    }

    #[test]
    fn content_disposition_escapes() {
        assert_eq!(
            content_disposition("a\"b\\c ü(1).pdf"),
            "attachment; filename=\"a_b_c _(1).pdf\"; filename*=UTF-8''a%22b%5Cc%20%C3%BC%281%29.pdf"
        );
    }
}
