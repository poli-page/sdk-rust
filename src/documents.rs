//! The `documents` namespace: `client.documents.{get, preview, thumbnails,
//! delete, proof, verify, verify_bytes, verify_file}`.
//!
//! Spec §6 / Node `src/documents.ts`.

use std::path::Path;
use std::sync::Arc;

use http::Method;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;

use crate::client::{auto_idempotency_key, ClientInner, HttpAttempt, ParsedResponse};
use crate::internal::constants::{
    HEADER_DOCUMENT_PAGE_COUNT, PATH_DOCUMENTS, PATH_INTEGRITY_VERIFY,
};
use crate::internal::url::encode_path_segment;
use crate::types::document::attach_client;
use crate::{
    DocumentDescriptor, DocumentPreviewResult, DocumentProofResult, Error, Thumbnail,
    ThumbnailOptions, VerifyResult,
};

/// The `client.documents` namespace. Cheap to clone — internally an
/// `Arc<ClientInner>`.
#[derive(Clone)]
#[must_use = "a Documents handle is only useful when one of its methods is called"]
pub struct Documents {
    inner: Arc<ClientInner>,
}

impl std::fmt::Debug for Documents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Documents").finish_non_exhaustive()
    }
}

/// Build a [`DocumentPreviewResult`] from a `text/html` answer plus its
/// `X-Document-Page-Count` header. Shared by `documents.preview` and
/// `render.preview`; `operation` names the caller in the error message.
pub(crate) fn preview_from_response(
    resp: &ParsedResponse,
    operation: &str,
) -> Result<DocumentPreviewResult, Error> {
    let html = String::from_utf8(resp.body.to_vec()).map_err(|e| Error::Internal {
        message: format!("{operation} body was not valid UTF-8: {e}"),
        status: Some(resp.status),
    })?;
    // NaN-tolerant: missing/unparseable header → 0 (Node behavior).
    let page_count = resp
        .headers
        .get(HEADER_DOCUMENT_PAGE_COUNT)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    Ok(DocumentPreviewResult { html, page_count })
}

impl Documents {
    pub(crate) fn new(inner: Arc<ClientInner>) -> Self {
        Self { inner }
    }

    /// Retrieve a stored document by ID, returning its descriptor and a fresh
    /// `presigned_pdf_url` (15-minute TTL — call this again to re-mint).
    ///
    /// Spec §6.1. GET `/v1/documents/:id`.
    ///
    /// # Errors
    ///
    /// - [`Error::NotFound`] when no document with this ID exists.
    /// - [`Error::Gone`] when the document was deleted.
    /// - [`Error::Auth`] / [`Error::PermissionDenied`] on credential issues.
    /// - [`Error::InvalidResponse`] when a 2xx answer's body is not JSON
    ///   (`invalid_response`, not retried).
    /// - [`Error::Internal`] when the response body is JSON but not a
    ///   document descriptor.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let doc = client.documents.get("doc_abc123").await?;
    /// let pdf = doc.download_pdf().await?;
    /// # let _ = pdf; Ok(()) }
    /// ```
    pub async fn get(&self, id: &str) -> Result<DocumentDescriptor, Error> {
        let path = format!("{PATH_DOCUMENTS}/{}", encode_path_segment(id));
        let raw: DocumentDescriptor = execute_get_json(&self.inner, &path).await?;
        Ok(attach_client(raw, Arc::clone(&self.inner)))
    }

    /// Retrieve a stored document's paginated HTML. Performs no rendering on
    /// the server (no quota counter increments). Spec §6.2.
    ///
    /// The deployed API responds with `text/html` directly and exposes the
    /// page count via the `X-Document-Page-Count` header — the SDK assembles
    /// the [`DocumentPreviewResult`] envelope here.
    ///
    /// # Errors
    ///
    /// Mirrors [`Self::get`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let preview = client.documents.preview("doc_abc123").await?;
    /// println!("{} pages: {}", preview.page_count, preview.html.len());
    /// # Ok(()) }
    /// ```
    pub async fn preview(&self, id: &str) -> Result<DocumentPreviewResult, Error> {
        let path = format!("{PATH_DOCUMENTS}/{}/preview", encode_path_segment(id));
        let attempt = HttpAttempt {
            method: Method::GET,
            path: &path,
            body: None,
            idempotency_key: None,
            timeout: None,
        };
        let resp = self.inner.execute(attempt).await?;
        preview_from_response(&resp, "documents.preview")
    }

    /// Generate page thumbnails for a stored document. Spec §6.3.
    /// POSTs `/v1/documents/:id/thumbnails` with the options wrapped under a
    /// `thumbnails` key (a deployed-API quirk), or `{}` when no option is set
    /// so every API default applies (short side 400, JPEG). Options are not
    /// range-checked here: the API answers `400 VALIDATION_ERROR`. Unwraps
    /// the server's `{ thumbnails: [...] }` envelope and returns the array.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::{PoliPage, ThumbnailFormat, ThumbnailOptions};
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// // API defaults: JPEG, 400 px on the short side.
    /// let thumbs = client.documents.thumbnails("doc_abc123", None).await?;
    /// // Or pick the options you need.
    /// let thumbs = client.documents.thumbnails(
    ///     "doc_abc123",
    ///     Some(ThumbnailOptions { format: Some(ThumbnailFormat::Webp), ..ThumbnailOptions::new().short_side(320) }),
    /// ).await?;
    /// for t in &thumbs {
    ///     println!("page {} — {}×{}", t.page, t.width, t.height);
    /// }
    /// # Ok(()) }
    /// ```
    pub async fn thumbnails(
        &self,
        id: &str,
        options: Option<ThumbnailOptions>,
    ) -> Result<Vec<Thumbnail>, Error> {
        let path = format!("{PATH_DOCUMENTS}/{}/thumbnails", encode_path_segment(id));
        let options = serde_json::to_value(options.unwrap_or_default()).map_err(|e| {
            Error::InvalidOptions {
                message: format!("could not serialize thumbnail options: {e}"),
            }
        })?;
        // Wire-body wrap: { "thumbnails": <options> }, or {} with no option set.
        let body = if options == serde_json::json!({}) {
            options
        } else {
            let mut body = serde_json::Map::new();
            body.insert("thumbnails".to_owned(), options);
            serde_json::Value::Object(body)
        };
        let idempotency_key = auto_idempotency_key();
        let attempt = HttpAttempt {
            method: Method::POST,
            path: &path,
            body: Some(&body),
            idempotency_key: Some(&idempotency_key),
            timeout: None,
        };
        let resp = self.inner.execute(attempt).await?;
        let envelope: ThumbnailsResponse = self.inner.decode_json(&resp, "thumbnails response")?;
        Ok(envelope.thumbnails)
    }

    /// Soft-delete a stored document. The PDF is purged from storage;
    /// metadata is retained for audit. Spec §6.4. DELETE `/v1/documents/:id`.
    ///
    /// Idempotent: the API answers `204` for an already-deleted document
    /// too, so a re-delete resolves with `Ok(())`.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// client.documents.delete("doc_abc123").await?;
    /// # Ok(()) }
    /// ```
    pub async fn delete(&self, id: &str) -> Result<(), Error> {
        let path = format!("{PATH_DOCUMENTS}/{}", encode_path_segment(id));
        let attempt = HttpAttempt {
            method: Method::DELETE,
            path: &path,
            body: None,
            idempotency_key: None,
            timeout: None,
        };
        let _ = self.inner.execute(attempt).await?;
        Ok(())
    }

    /// Retrieve the proof of a document's generation, the recorded hashes and
    /// the same payload signed by Poli Page as a compact JWS.
    ///
    /// Spec §7.7. GET `/v1/documents/:id/proof`. Unlike the other documents
    /// methods it also answers for a deleted or expired document:
    /// `proof.document.state` says which. The SDK does not verify the
    /// signature and makes no JWKS call: to check it offline, fetch
    /// `/.well-known/jwks.json` and verify [`DocumentProofResult::jws`] with a
    /// JOSE library.
    ///
    /// # Errors
    ///
    /// - [`Error::NotFound`] with code `PROOF_NOT_AVAILABLE` when no hash was
    ///   recorded for the document, or `DOCUMENT_NOT_FOUND` when there is no
    ///   such document.
    /// - [`Error::Api`] with code `PROOF_SIGNING_UNAVAILABLE` (503, retried
    ///   like any 5xx) when the API cannot sign the proof right now.
    /// - [`Error::Auth`] / [`Error::PermissionDenied`] on credential issues.
    /// - [`Error::InvalidResponse`] when a 2xx answer's body is not JSON
    ///   (`invalid_response`, not retried).
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let result = client.documents.proof("doc_abc123").await?;
    /// println!("PDF hash: {}", result.proof.hashes.pdf_sha256);
    /// println!("signed proof: {}", result.jws);
    /// # Ok(()) }
    /// ```
    pub async fn proof(&self, id: &str) -> Result<DocumentProofResult, Error> {
        let path = format!("{PATH_DOCUMENTS}/{}/proof", encode_path_segment(id));
        execute_get_json(&self.inner, &path).await
    }

    /// Find the documents of the key's organization, environment and project
    /// scope whose PDF has this SHA-256, newest first.
    ///
    /// Spec §7.8. POST `/v1/integrity/verify` with `{ "sha256": ... }`. No
    /// match is an empty [`VerifyResult::matches`], never an error. The value
    /// is sent as given: one that is not 64 lowercase hex characters gets the
    /// API's `400 VALIDATION_ERROR`. To hash a PDF you hold, use
    /// [`Self::verify_bytes`] or [`Self::verify_file`].
    ///
    /// # Errors
    ///
    /// - [`Error::BadRequest`] with code `VALIDATION_ERROR` for a value that
    ///   is not a lowercase SHA-256.
    /// - [`Error::Auth`] / [`Error::PermissionDenied`] on credential issues.
    /// - [`Error::InvalidResponse`] when a 2xx answer's body is not JSON
    ///   (`invalid_response`, not retried).
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    /// let result = client.documents.verify(sha256).await?;
    /// for m in &result.matches {
    ///     println!("{} ({})", m.document_id, m.state);
    /// }
    /// # Ok(()) }
    /// ```
    pub async fn verify(&self, sha256: &str) -> Result<VerifyResult, Error> {
        let body = serde_json::json!({ "sha256": sha256 });
        let idempotency_key = auto_idempotency_key();
        let attempt = HttpAttempt {
            method: Method::POST,
            path: PATH_INTEGRITY_VERIFY,
            body: Some(&body),
            idempotency_key: Some(&idempotency_key),
            timeout: None,
        };
        let resp = self.inner.execute(attempt).await?;
        self.inner.decode_json(&resp, "verify response")
    }

    /// Hash the bytes with SHA-256 here, then [`Self::verify`] the hash. The
    /// bytes are never uploaded. Only the slice given is hashed.
    ///
    /// # Errors
    ///
    /// Mirrors [`Self::verify`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let pdf = std::fs::read("invoice.pdf")?;
    /// let result = client.documents.verify_bytes(&pdf).await?;
    /// println!("{} match(es)", result.matches.len());
    /// # Ok(()) }
    /// ```
    pub async fn verify_bytes(&self, bytes: &[u8]) -> Result<VerifyResult, Error> {
        self.verify(&sha256_hex(bytes)).await
    }

    /// Hash the file at `path` with SHA-256 here, then [`Self::verify`] the
    /// hash. The file is read in chunks, never whole into memory, and is
    /// never uploaded.
    ///
    /// Only a regular file is read. The path's attributes are checked first
    /// (a symbolic link is followed), before the path is opened, and
    /// anything that is not a regular file is refused: opening a FIFO, for
    /// one, waits for a writer, and dropping this future would not end that
    /// wait. To hash a stream, collect it and use [`Self::verify_bytes`].
    ///
    /// # Errors
    ///
    /// - [`Error::Read`] (`io_error`, `Failed to read file: <path>: <reason>`,
    ///   `<path>` as given, no status, never retried, no request sent) when
    ///   the path does not exist, is not a regular file (`not a regular
    ///   file`: a directory, a FIFO, a device, a socket) or cannot be read.
    ///   The I/O error is the `source()`.
    /// - Otherwise the errors of [`Self::verify`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let result = client.documents.verify_file("invoice.pdf").await?;
    /// println!("{} match(es)", result.matches.len());
    /// # Ok(()) }
    /// ```
    pub async fn verify_file(&self, path: impl AsRef<Path>) -> Result<VerifyResult, Error> {
        let path = path.as_ref();
        let sha256 = hash_file(path).await.map_err(|source| Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        self.verify(&sha256).await
    }
}

/// Bytes read from a file per step: the memory `verify_file` holds, whatever
/// the file's size.
const HASH_CHUNK_BYTES: usize = 64 * 1024;

/// SHA-256 of `data`, as 64 lowercase hex characters.
fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let digest: &[u8] = digest.as_ref();
    hex(digest)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // Writing to a String cannot fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// SHA-256 of the regular file at `path`, read in chunks. The path's
/// attributes are read first (`metadata` follows symbolic links), and the
/// path is opened only when it is a regular file: opening a FIFO blocks
/// until a writer appears.
async fn hash_file(path: &Path) -> std::io::Result<String> {
    if !tokio::fs::metadata(path).await?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0_u8; HASH_CHUNK_BYTES];
    loop {
        let read = file.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
    }
    let digest = hasher.finalize();
    let digest: &[u8] = digest.as_ref();
    Ok(hex(digest))
}

/// Server response envelope for `thumbnails` — the SDK unwraps it before
/// returning to the caller.
#[derive(Debug, Deserialize)]
struct ThumbnailsResponse {
    thumbnails: Vec<Thumbnail>,
}

/// GET a path and deserialise the JSON response. Crate-private — namespace
/// methods use this for the standard "GET, then parse" pattern.
pub(crate) async fn execute_get_json<T>(inner: &Arc<ClientInner>, path: &str) -> Result<T, Error>
where
    T: serde::de::DeserializeOwned,
{
    let attempt = HttpAttempt {
        method: Method::GET,
        path,
        body: None,
        idempotency_key: None,
        timeout: None,
    };
    let resp = inner.execute(attempt).await?;
    inner.decode_json(&resp, "response body")
}
