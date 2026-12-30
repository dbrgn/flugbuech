//! Documents attached to glider events, e.g. inspection reports or invoices.

use std::convert::TryFrom;

use jiff::Timestamp;
use rocket::{
    data::{Data, ToByteUnit},
    delete, error, get,
    http::{ContentType, Status},
    post, routes,
    serde::json::Json,
    Route,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth,
    data::{self, CreateDocumentError},
    glider_events::{ensure_glider_owner, get_event_for_glider},
    models::{
        DocumentContentType, GliderEventDocumentInfo, NewGliderEventDocument, MAX_DOCUMENTS_PER_EVENT,
        MAX_DOCUMENT_BYTES,
    },
    responders::{ApiError, FileAttachment},
};

/// Maximum length of a sanitized filename, in characters.
const MAX_FILENAME_CHARS: usize = 255;

const PDF_MAGIC: &[u8] = b"%PDF-";
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];

/// Detect the content type of a document from its magic bytes.
///
/// Returns `None` for anything that is not a PDF, PNG or JPEG. The client
/// supplied content type is never trusted.
pub fn detect_document_type(bytes: &[u8]) -> Option<DocumentContentType> {
    if bytes.starts_with(PDF_MAGIC) {
        Some(DocumentContentType::Pdf)
    } else if bytes.starts_with(PNG_MAGIC) {
        Some(DocumentContentType::Png)
    } else if bytes.starts_with(JPEG_MAGIC) {
        Some(DocumentContentType::Jpeg)
    } else {
        None
    }
}

/// Turn a client supplied filename into a safe filename for downloads.
///
/// Only the part after the last `/` or `\` is kept, and only the characters
/// allowed by [`is_allowed_char`]. The name always ends with an extension of
/// the detected content type: if it's missing or different, it's appended.
/// The part before the extension is trimmed (including dots) and shortened, so
/// that the whole name has at most 255 characters. If nothing is left of it,
/// `document` is used.
pub fn sanitize_filename(name: &str, content_type: DocumentContentType) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .expect("rsplit always yields at least one item");
    let cleaned: String = base.chars().filter(|&c| is_allowed_char(c)).collect();

    let (stem, extension) = match cleaned.trim_end().rsplit_once('.') {
        Some((stem, extension)) if content_type.accepts_extension(extension) => (stem, extension),
        _ => (cleaned.as_str(), content_type.extension()),
    };
    let max_stem_chars = MAX_FILENAME_CHARS - extension.chars().count() - 1;
    let stem: String = trim_stem(stem).chars().take(max_stem_chars).collect();
    let stem = match trim_stem(&stem) {
        "" => "document",
        stem => stem,
    };
    format!("{stem}.{extension}")
}

/// Trim whitespace and dots, which would otherwise end up hidden or doubled
/// around the extension.
fn trim_stem(stem: &str) -> &str {
    stem.trim_matches(|c: char| c == '.' || c.is_whitespace())
}

/// Whether a character is kept in filenames.
///
/// Only letters, marks, numbers, punctuation, symbols and spaces are allowed,
/// except `"`. This removes, among others, control characters, line breaks and
/// invisible formatting or bidi control characters, which can make a name like
/// `fdp.exe` look like `exe.pdf` in download dialogs.
fn is_allowed_char(c: char) -> bool {
    use unicode_general_category::{get_general_category, GeneralCategory as Gc};

    c != '"'
        && matches!(
            get_general_category(c),
            Gc::UppercaseLetter
                | Gc::LowercaseLetter
                | Gc::TitlecaseLetter
                | Gc::ModifierLetter
                | Gc::OtherLetter
                | Gc::NonspacingMark
                | Gc::SpacingMark
                | Gc::EnclosingMark
                | Gc::DecimalNumber
                | Gc::LetterNumber
                | Gc::OtherNumber
                | Gc::ConnectorPunctuation
                | Gc::DashPunctuation
                | Gc::OpenPunctuation
                | Gc::ClosePunctuation
                | Gc::InitialPunctuation
                | Gc::FinalPunctuation
                | Gc::OtherPunctuation
                | Gc::MathSymbol
                | Gc::CurrencySymbol
                | Gc::ModifierSymbol
                | Gc::OtherSymbol
                | Gc::SpaceSeparator
        )
}

/// The metadata of a document attached to a glider event.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiGliderEventDocument {
    id: i32,
    filename: String,
    content_type: DocumentContentType,
    size_bytes: u32,
    uploaded_at: Timestamp,
}

impl From<GliderEventDocumentInfo> for ApiGliderEventDocument {
    fn from(info: GliderEventDocumentInfo) -> Self {
        Self {
            id: info.id,
            filename: info.filename,
            content_type: info.content_type,
            // Stored as a signed integer, since Postgres has no unsigned types
            size_bytes: u32::try_from(info.size_bytes).expect("the database ensures a positive size"),
            uploaded_at: info.uploaded_at,
        }
    }
}

/// The HTTP content type of a document.
fn http_content_type(content_type: DocumentContentType) -> ContentType {
    match content_type {
        DocumentContentType::Pdf => ContentType::PDF,
        DocumentContentType::Png => ContentType::PNG,
        DocumentContentType::Jpeg => ContentType::JPEG,
    }
}

/// Turn a status of the ownership checks into an API error.
fn ownership_error(status: Status) -> ApiError {
    match status {
        Status::Forbidden => ApiError::Forbidden,
        Status::NotFound => ApiError::NotFound,
        _ => ApiError::InternalError,
    }
}

/// Attach a document to an event of a glider.
///
/// The body contains the raw file. Its type is detected from its contents, the
/// request content type is ignored.
#[post(
    "/gliders/<glider_id>/events/<event_id>/documents?<filename>",
    data = "<body>"
)]
pub async fn upload(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
    filename: Option<String>,
    body: Data<'_>,
) -> Result<(Status, Json<ApiGliderEventDocument>), ApiError> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id)
        .await
        .map_err(ownership_error)?;
    let event = get_event_for_glider(&database, glider_id, event_id)
        .await
        .map_err(ownership_error)?;
    // Optional in the route, so that a missing filename isn't answered with
    // the 401 of the fallback route
    let Some(filename) = filename else {
        return Err(ApiError::InvalidData {
            message: "Missing filename".into(),
        });
    };

    // Read the file
    let bytes = body
        .open(MAX_DOCUMENT_BYTES.bytes())
        .into_bytes()
        .await
        .map_err(|e| {
            error!("Could not read uploaded document: {e}");
            ApiError::InternalError
        })?;
    if !bytes.is_complete() {
        return Err(ApiError::PayloadTooLarge {
            message: format!("Files can be at most {} MiB", MAX_DOCUMENT_BYTES / 1024 / 1024),
        });
    }
    let bytes = bytes.into_inner();
    let Some(content_type) = detect_document_type(&bytes) else {
        return Err(ApiError::InvalidData {
            message: "Only PDF, PNG and JPEG files are allowed".into(),
        });
    };

    // Store it
    let new_document = NewGliderEventDocument {
        glider_event_id: event.id,
        filename: sanitize_filename(&filename, content_type),
        content_type,
        // Never fails, since the size is limited to `MAX_DOCUMENT_BYTES`
        size_bytes: i32::try_from(bytes.len()).map_err(|_| ApiError::InternalError)?,
        data: bytes,
    };
    let info = database
        .run(move |db| data::create_glider_event_document(db, &new_document))
        .await
        .map_err(|e| match e {
            CreateDocumentError::EventNotFound => ApiError::NotFound,
            CreateDocumentError::LimitReached => ApiError::Conflict {
                message: format!("An event can have at most {MAX_DOCUMENTS_PER_EVENT} documents"),
            },
            CreateDocumentError::Database(e) => {
                error!("Could not create glider event document: {e}");
                ApiError::InternalError
            }
        })?;
    Ok((Status::Created, Json(info.into())))
}

#[post("/gliders/<glider_id>/events/<event_id>/documents", rank = 2)]
#[allow(unused_variables)]
pub fn upload_nologin(glider_id: i32, event_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Download a document of an event of a glider.
#[get("/gliders/<glider_id>/events/<event_id>/documents/<document_id>")]
pub async fn download(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
    document_id: i32,
) -> Result<FileAttachment, Status> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id).await?;
    let event = get_event_for_glider(&database, glider_id, event_id).await?;

    let document = database
        .run(move |db| data::get_glider_event_document(db, event.id, document_id))
        .await
        .ok_or(Status::NotFound)?;
    Ok(FileAttachment::new(
        document.data,
        http_content_type(document.content_type),
        &document.filename,
    ))
}

#[get("/gliders/<glider_id>/events/<event_id>/documents/<document_id>", rank = 2)]
#[allow(unused_variables)]
pub fn download_nologin(glider_id: i32, event_id: i32, document_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Delete a document of an event of a glider.
#[delete("/gliders/<glider_id>/events/<event_id>/documents/<document_id>")]
pub async fn delete(
    database: data::Database,
    user: auth::AuthUser,
    glider_id: i32,
    event_id: i32,
    document_id: i32,
) -> Result<Status, Status> {
    let user = user.into_inner();
    ensure_glider_owner(&database, user.id, glider_id).await?;
    let event = get_event_for_glider(&database, glider_id, event_id).await?;

    database
        .run(move |db| data::delete_glider_event_document(db, event.id, document_id))
        .await
        .map_err(|e| match e {
            diesel::result::Error::NotFound => Status::NotFound,
            e => {
                error!("Could not delete glider event document: {e}");
                Status::InternalServerError
            }
        })?;
    Ok(Status::NoContent)
}

#[delete("/gliders/<glider_id>/events/<event_id>/documents/<document_id>", rank = 2)]
#[allow(unused_variables)]
pub fn delete_nologin(glider_id: i32, event_id: i32, document_id: i32) -> ApiError {
    ApiError::MissingAuthentication
}

/// Return vec of all API routes.
pub fn api_routes() -> Vec<Route> {
    routes![
        upload,
        upload_nologin,
        download,
        download_nologin,
        delete,
        delete_nologin,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_pdf_png_jpeg() {
        assert_eq!(
            detect_document_type(b"%PDF-1.7\n..."),
            Some(DocumentContentType::Pdf)
        );
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(b"rest of the image");
        assert_eq!(detect_document_type(&png), Some(DocumentContentType::Png));
        assert_eq!(
            detect_document_type(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(DocumentContentType::Jpeg)
        );
    }

    #[test]
    fn detect_rejects_others() {
        assert_eq!(detect_document_type(b"hello.pdf"), None);
        assert_eq!(detect_document_type(b""), None);
        assert_eq!(detect_document_type(b"%PDF"), None);
        assert_eq!(detect_document_type(b"<svg"), None);
        assert_eq!(detect_document_type(&[0xFF, 0xD8]), None);
    }

    #[test]
    fn sanitize_filename_keeps_unicode() {
        assert_eq!(
            sanitize_filename("Prüfbericht 2026 (Ĉeko) №1 – 50 €.pdf", DocumentContentType::Pdf),
            "Prüfbericht 2026 (Ĉeko) №1 – 50 €.pdf"
        );
    }

    #[test]
    fn sanitize_filename_strips_paths() {
        assert_eq!(
            sanitize_filename("../../etc/passwd", DocumentContentType::Pdf),
            "passwd.pdf"
        );
        assert_eq!(
            sanitize_filename("C:\\Users\\x\\scan.jpg", DocumentContentType::Jpeg),
            "scan.jpg"
        );
    }

    #[test]
    fn sanitize_filename_strips_controls_and_quotes() {
        assert_eq!(
            sanitize_filename("a\r\nb\"c\td.pdf", DocumentContentType::Pdf),
            "abcd.pdf"
        );
    }

    #[test]
    fn sanitize_filename_fallback() {
        for name in ["", "   ", "...", "/", ".pdf", " . .pdf"] {
            assert_eq!(
                sanitize_filename(name, DocumentContentType::Pdf),
                "document.pdf",
                "input: {name:?}"
            );
        }
    }

    #[test]
    fn sanitize_filename_strips_invisible_characters() {
        assert_eq!(
            sanitize_filename("invoice\u{202E}fdp.exe", DocumentContentType::Pdf),
            "invoicefdp.exe.pdf"
        );
        // Line separator, Arabic letter mark, zero width space, private use
        // and unassigned characters
        assert_eq!(
            sanitize_filename(
                "a\u{2028}b\u{061C}c\u{200B}d\u{E000}e\u{0378}.pdf",
                DocumentContentType::Pdf
            ),
            "abcde.pdf"
        );
    }

    #[test]
    fn sanitize_filename_keeps_matching_extension() {
        assert_eq!(
            sanitize_filename("Scan.PDF", DocumentContentType::Pdf),
            "Scan.PDF"
        );
        assert_eq!(
            sanitize_filename("photo.jpeg", DocumentContentType::Jpeg),
            "photo.jpeg"
        );
        assert_eq!(
            sanitize_filename("photo.JPG", DocumentContentType::Jpeg),
            "photo.JPG"
        );
    }

    #[test]
    fn sanitize_filename_appends_missing_or_wrong_extension() {
        assert_eq!(sanitize_filename("scan", DocumentContentType::Pdf), "scan.pdf");
        assert_eq!(sanitize_filename("scan.", DocumentContentType::Pdf), "scan.pdf");
        assert_eq!(
            sanitize_filename("invoice.png", DocumentContentType::Pdf),
            "invoice.png.pdf"
        );
        assert_eq!(sanitize_filename("photo", DocumentContentType::Jpeg), "photo.jpg");
    }

    #[test]
    fn sanitize_filename_truncates_and_keeps_extension() {
        let sanitized = sanitize_filename(&format!("{}.png", "ü".repeat(300)), DocumentContentType::Png);
        assert_eq!(sanitized, format!("{}.png", "ü".repeat(251)));
        assert_eq!(sanitized.chars().count(), 255);

        let sanitized = sanitize_filename(&"ü".repeat(300), DocumentContentType::Png);
        assert_eq!(sanitized, format!("{}.png", "ü".repeat(251)));
    }

    #[test]
    fn sanitize_filename_truncates_without_trailing_whitespace_or_dots() {
        let name = format!("{} b.pdf", "a".repeat(250));
        assert_eq!(
            sanitize_filename(&name, DocumentContentType::Pdf),
            format!("{}.pdf", "a".repeat(250))
        );
        let name = format!("{}..b.pdf", "a".repeat(250));
        assert_eq!(
            sanitize_filename(&name, DocumentContentType::Pdf),
            format!("{}.pdf", "a".repeat(250))
        );
    }

    // API tests

    use jiff::civil;
    use rocket::{
        http::{ContentType, RawStr, Status},
        local::blocking::{Client, LocalResponse},
        serde::json::{serde_json, Value},
    };

    use crate::{
        data, glider_events,
        models::{GliderEventType, NewGlider, NewGliderEvent, MAX_DOCUMENTS_PER_EVENT, MAX_DOCUMENT_BYTES},
        test_utils::{make_test_config, DbTestContext},
    };

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage data";
    const PDF: &[u8] = b"%PDF-1.7\ndocument data";

    fn make_client() -> Client {
        let app = rocket::custom(make_test_config())
            .attach(data::Database::fairing())
            .mount("/", [api_routes(), glider_events::api_routes()].concat());
        Client::untracked(app).expect("valid rocket instance")
    }

    /// Add a glider with a unique model name.
    fn add_glider(ctx: &DbTestContext, user_id: i32) -> i32 {
        let mut conn = ctx.force_get_conn();
        let user = data::get_user(&mut conn, user_id).unwrap();
        let glider_count = data::get_gliders_for_user(&mut conn, &user).len();
        data::create_glider(
            &mut conn,
            NewGlider {
                user_id,
                manufacturer: "Ozone".into(),
                model: format!("Enzo {}", glider_count + 1),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    }

    /// Add an event of type "other" on the given date.
    fn add_event(ctx: &DbTestContext, glider_id: i32, day: i8) -> i32 {
        data::create_glider_event(
            &mut ctx.force_get_conn(),
            &NewGliderEvent {
                glider_id,
                event_type: GliderEventType::Other,
                event_date: civil::date(2025, 3, day),
                performed_by: None,
                cost: None,
                cost_currency: None,
                notes: None,
                flight_id: None,
                counts_for_next_inspection: false,
                next_inspection_months: None,
                next_inspection_hours: None,
            },
        )
        .unwrap()
        .id
    }

    fn documents_path(glider_id: i32, event_id: i32) -> String {
        format!("/gliders/{glider_id}/events/{event_id}/documents")
    }

    fn document_path(glider_id: i32, event_id: i32, document_id: i32) -> String {
        format!("{}/{document_id}", documents_path(glider_id, event_id))
    }

    /// Upload a document as user 1.
    fn upload<'a>(
        client: &'a Client,
        ctx: &DbTestContext,
        glider_id: i32,
        event_id: i32,
        filename: &str,
        body: &[u8],
    ) -> LocalResponse<'a> {
        let filename = RawStr::new(filename).percent_encode();
        client
            .post(format!(
                "{}?filename={filename}",
                documents_path(glider_id, event_id)
            ))
            .header(ContentType::Binary)
            .body(body)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch()
    }

    /// Upload a document as user 1 and return its ID.
    fn upload_ok(client: &Client, ctx: &DbTestContext, glider_id: i32, event_id: i32, body: &[u8]) -> i32 {
        let response = upload(client, ctx, glider_id, event_id, "scan.png", body);
        assert_eq!(response.status(), Status::Created);
        response.into_json::<Value>().unwrap()["id"].as_i64().unwrap() as i32
    }

    fn download<'a>(client: &'a Client, ctx: &DbTestContext, path: String) -> LocalResponse<'a> {
        client
            .get(path)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch()
    }

    fn delete_document(client: &Client, ctx: &DbTestContext, path: String) -> Status {
        client
            .delete(path)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch()
            .status()
    }

    /// The number of documents stored for an event.
    fn document_count(ctx: &DbTestContext, glider_id: i32, event_id: i32) -> usize {
        data::get_glider_event_document_infos_for_glider(&mut ctx.force_get_conn(), glider_id)
            .into_iter()
            .filter(|info| info.glider_event_id == event_id)
            .count()
    }

    #[test]
    fn upload_download_delete_roundtrip() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        // Upload
        let response = upload(&client, &ctx, glider_id, event_id, "scan.png", PNG);
        assert_eq!(response.status(), Status::Created);
        let document = response.into_json::<Value>().unwrap();
        assert_eq!(document["contentType"], "image/png");
        assert_eq!(document["sizeBytes"], PNG.len());
        assert_eq!(document["filename"], "scan.png");
        assert!(document["uploadedAt"].is_string());
        let document_id = document["id"].as_i64().unwrap() as i32;
        let path = document_path(glider_id, event_id, document_id);

        // Download
        let response = download(&client, &ctx, path.clone());
        assert_eq!(response.status(), Status::Ok);
        assert_eq!(response.content_type(), Some(ContentType::PNG));
        assert_eq!(response.into_bytes().unwrap(), PNG);

        // Delete
        assert_eq!(delete_document(&client, &ctx, path.clone()), Status::NoContent);
        assert_eq!(download(&client, &ctx, path.clone()).status(), Status::NotFound);
        assert_eq!(delete_document(&client, &ctx, path), Status::NotFound);
    }

    #[test]
    fn upload_ignores_client_content_type() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        let filename = "report.png";
        let response = client
            .post(format!(
                "{}?filename={filename}",
                documents_path(glider_id, event_id)
            ))
            .header(ContentType::PNG)
            .body(PDF)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(response.status(), Status::Created);
        assert_eq!(
            response.into_json::<Value>().unwrap()["contentType"],
            "application/pdf"
        );
    }

    #[test]
    fn upload_rejects_wrong_type() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        for body in [b"just some text".as_slice(), b""] {
            let response = upload(&client, &ctx, glider_id, event_id, "x.pdf", body);
            assert_eq!(response.status(), Status::BadRequest);
            let error = response.into_json::<Value>().unwrap();
            assert_eq!(
                error["error"]["description"],
                "Only PDF, PNG and JPEG files are allowed"
            );
        }
        assert_eq!(document_count(&ctx, glider_id, event_id), 0);
    }

    #[test]
    fn upload_size_limit() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        // Exactly at the limit
        let mut body = PDF.to_vec();
        body.resize(MAX_DOCUMENT_BYTES, b' ');
        let response = upload(&client, &ctx, glider_id, event_id, "big.pdf", &body);
        assert_eq!(response.status(), Status::Created);
        assert_eq!(
            response.into_json::<Value>().unwrap()["sizeBytes"],
            MAX_DOCUMENT_BYTES
        );

        // One byte more
        body.push(b' ');
        let response = upload(&client, &ctx, glider_id, event_id, "bigger.pdf", &body);
        assert_eq!(response.status(), Status::PayloadTooLarge);
        assert_eq!(document_count(&ctx, glider_id, event_id), 1);
    }

    #[test]
    fn upload_limit_per_event() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        for _ in 0..MAX_DOCUMENTS_PER_EVENT {
            upload_ok(&client, &ctx, glider_id, event_id, PNG);
        }
        let response = upload(&client, &ctx, glider_id, event_id, "scan.png", PNG);
        assert_eq!(response.status(), Status::Conflict);
        let error = response.into_json::<Value>().unwrap();
        assert_eq!(
            error["error"]["description"],
            "An event can have at most 5 documents"
        );
        assert_eq!(document_count(&ctx, glider_id, event_id), 5);
    }

    #[test]
    fn document_ownership() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);
        let other_event_id = add_event(&ctx, glider_id, 2);
        let other_glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let other_glider_event_id = add_event(&ctx, other_glider_id, 1);
        let document_id = upload_ok(&client, &ctx, glider_id, event_id, PNG);
        let path = document_path(glider_id, event_id, document_id);

        // Another user's glider
        let as_user2 = |request: rocket::local::blocking::LocalRequest<'_>| {
            request
                .private_cookie(ctx.auth_cookie_user2())
                .cookie(ctx.username_cookie())
                .dispatch()
                .status()
        };
        let upload_path = format!("{}?filename=x.png", documents_path(glider_id, event_id));
        assert_eq!(as_user2(client.post(upload_path).body(PNG)), Status::Forbidden);
        assert_eq!(as_user2(client.get(path.clone())), Status::Forbidden);
        assert_eq!(as_user2(client.delete(path.clone())), Status::Forbidden);

        // An event of another glider
        let response = upload(&client, &ctx, glider_id, other_glider_event_id, "x.png", PNG);
        assert_eq!(response.status(), Status::NotFound);
        let foreign_event_path = document_path(glider_id, other_glider_event_id, document_id);
        assert_eq!(
            download(&client, &ctx, foreign_event_path.clone()).status(),
            Status::NotFound
        );
        assert_eq!(
            delete_document(&client, &ctx, foreign_event_path),
            Status::NotFound
        );

        // A document of another event
        let other_event_path = document_path(glider_id, other_event_id, document_id);
        assert_eq!(
            download(&client, &ctx, other_event_path.clone()).status(),
            Status::NotFound
        );
        assert_eq!(delete_document(&client, &ctx, other_event_path), Status::NotFound);

        // Without login
        let upload_path = format!("{}?filename=x.png", documents_path(glider_id, event_id));
        assert_eq!(
            client.post(upload_path).body(PNG).dispatch().status(),
            Status::Unauthorized
        );
        assert_eq!(client.get(path.clone()).dispatch().status(), Status::Unauthorized);
        assert_eq!(
            client.delete(path.clone()).dispatch().status(),
            Status::Unauthorized
        );

        // Nothing was changed
        assert_eq!(document_count(&ctx, glider_id, event_id), 1);
        assert_eq!(download(&client, &ctx, path).status(), Status::Ok);
    }

    #[test]
    fn download_headers() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        let response = upload(
            &client,
            &ctx,
            glider_id,
            event_id,
            "Prüfbericht \"2026\".pdf",
            PDF,
        );
        assert_eq!(response.status(), Status::Created);
        let document = response.into_json::<Value>().unwrap();
        assert_eq!(document["filename"], "Prüfbericht 2026.pdf");
        let document_id = document["id"].as_i64().unwrap() as i32;

        let response = download(&client, &ctx, document_path(glider_id, event_id, document_id));
        assert_eq!(response.status(), Status::Ok);
        assert_eq!(response.content_type(), Some(ContentType::PDF));
        let headers = response.headers();
        assert_eq!(
            headers.get_one("Content-Disposition"),
            Some(
                "attachment; filename=\"Pr_fbericht 2026.pdf\"; filename*=UTF-8''Pr%C3%BCfbericht%202026.pdf"
            )
        );
        assert_eq!(headers.get_one("X-Content-Type-Options"), Some("nosniff"));
    }

    #[test]
    fn event_list_includes_document_metadata() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let older_event_id = add_event(&ctx, glider_id, 1);
        let newer_event_id = add_event(&ctx, glider_id, 2);
        let empty_event_id = add_event(&ctx, glider_id, 3);
        let first = upload_ok(&client, &ctx, glider_id, newer_event_id, PNG);
        let other = upload_ok(&client, &ctx, glider_id, older_event_id, PDF);
        let second = upload_ok(&client, &ctx, glider_id, newer_event_id, PDF);

        let response = download(&client, &ctx, format!("/gliders/{glider_id}/events"));
        assert_eq!(response.status(), Status::Ok);
        let body = response.into_json::<Value>().unwrap();
        let events = body["events"].as_array().unwrap();
        let documents_of = |event_id: i32| {
            let event = events.iter().find(|event| event["id"] == event_id).unwrap();
            event["documents"].as_array().unwrap().clone()
        };
        let ids_of = |event_id: i32| -> Vec<i64> {
            documents_of(event_id)
                .iter()
                .map(|document| document["id"].as_i64().unwrap())
                .collect()
        };

        assert_eq!(ids_of(newer_event_id), vec![first as i64, second as i64]);
        assert_eq!(ids_of(older_event_id), vec![other as i64]);
        assert_eq!(documents_of(empty_event_id), Vec::<Value>::new());

        let document = &documents_of(older_event_id)[0];
        assert_eq!(document["contentType"], "application/pdf");
        assert_eq!(document["sizeBytes"], PDF.len());
        assert!(document.get("data").is_none());
        assert!(!serde_json::to_string(&body).unwrap().contains("\"data\""));
    }

    #[test]
    fn upload_requires_filename() {
        let ctx = DbTestContext::new();
        let client = make_client();
        let glider_id = add_glider(&ctx, ctx.testuser1.user.id);
        let event_id = add_event(&ctx, glider_id, 1);

        let response = client
            .post(documents_path(glider_id, event_id))
            .body(PDF)
            .private_cookie(ctx.auth_cookie_user1())
            .cookie(ctx.username_cookie())
            .dispatch();
        assert_eq!(response.status(), Status::BadRequest);
        assert_eq!(document_count(&ctx, glider_id, event_id), 0);

        // A filename that is empty after sanitizing gets a fallback
        let response = upload(&client, &ctx, glider_id, event_id, " ", PDF);
        assert_eq!(response.status(), Status::Created);
        assert_eq!(response.into_json::<Value>().unwrap()["filename"], "document.pdf");
    }
}
