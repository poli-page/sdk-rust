//! The `render` namespace — `client.render.{pdf, pdf_stream, document, preview}`.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::Method;

use crate::client::{auto_idempotency_key, ClientInner, HttpAttempt, PdfByteStream};
use crate::documents::preview_from_response;
use crate::internal::constants::PATH_PREVIEW;
use crate::types::document::attach_client;
use crate::{DocumentDescriptor, DocumentPreviewResult, Error, RenderInput};

/// The `client.render` namespace. Cheap to clone — internally an
/// `Arc<ClientInner>`.
#[derive(Clone)]
#[must_use = "a Render handle is only useful when one of its methods is called"]
pub struct Render {
    inner: Arc<ClientInner>,
}

impl std::fmt::Debug for Render {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Render").finish_non_exhaustive()
    }
}

impl Render {
    pub(crate) fn new(inner: Arc<ClientInner>) -> Self {
        Self { inner }
    }

    /// Render a PDF and return it as raw bytes. Two HTTP calls under the
    /// hood: `POST /v1/render` to produce a stored document, then `GET`
    /// against the descriptor's `presigned_pdf_url` to fetch the bytes.
    /// The second call is unauthenticated and not retried. The timeout (the
    /// input's, else the client's) bounds the whole download, body included.
    ///
    /// # Errors
    ///
    /// Same `Error::*` shape as [`Self::document`] for the first hop;
    /// second-hop failures (presigned URL expired, S3 unreachable, a
    /// download that outlasts the timeout, etc.) surface as
    /// [`Error::Download`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::{PoliPage, RenderInput};
    /// use serde_json::json;
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let pdf = client.render.pdf(RenderInput {
    ///     project: "billing".into(),
    ///     template: "invoice".into(),
    ///     data: json!({ "invoiceNumber": "INV-001" }),
    ///     ..Default::default()
    /// }).await?;
    /// // The returned `bytes::Bytes` derefs to `[u8]`, so most APIs
    /// // (`std::fs::write`, `Write::write_all`, hashers, …) accept it as-is.
    /// std::fs::write("invoice.pdf", &pdf)?;
    /// // If you really need a `Vec<u8>` (e.g. to mutate the buffer or hand
    /// // it to a sync API that demands ownership), use `.to_vec()`:
    /// let owned: Vec<u8> = pdf.to_vec();
    /// # let _ = owned;
    /// # Ok(()) }
    /// ```
    pub async fn pdf(&self, input: RenderInput) -> Result<Bytes, Error> {
        let timeout = self.download_timeout(&input);
        let descriptor = self.document(input).await?;
        self.inner
            .fetch_bytes(&descriptor.presigned_pdf_url, timeout)
            .await
    }

    /// Render a PDF and return a streaming view of its bytes. Identical wire
    /// behaviour to [`Self::pdf`] — two hops with the same auth/retry rules
    /// — but the second hop's body is streamed chunk-by-chunk instead of
    /// buffered into `Bytes`. Use this when piping directly into an outgoing
    /// HTTP response, an S3 upload, or a file without wanting the whole PDF
    /// in memory at once.
    ///
    /// The timeout (the input's, else the client's) bounds the wait for the
    /// download's first byte and each gap between two chunks, not the total,
    /// so a large PDF read at the caller's pace is not cut off. Past it, the
    /// stream yields `DOWNLOAD_FAILED` (`Failed to download PDF: timeout`).
    ///
    /// The returned [`PdfByteStream`] implements
    /// `futures_core::Stream<Item = Result<Bytes, Error>>`. Consume it with
    /// `futures::StreamExt` (or a `while let Some(chunk) = stream.next()`
    /// loop where `next()` is provided by `StreamExt`).
    ///
    /// # Errors
    ///
    /// First-hop errors mirror [`Self::document`]. Second-hop *header* errors
    /// (non-2xx, network, timeout) surface synchronously here as
    /// [`Error::Download`]; chunk-level errors mid-stream (a broken body, an
    /// idle timeout) surface as `Err` items inside the stream itself.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::{PoliPage, RenderInput};
    /// use serde_json::json;
    /// use std::future::poll_fn;
    /// use std::pin::Pin;
    /// use futures_core::Stream;
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let mut stream = std::pin::pin!(client.render.pdf_stream(RenderInput {
    ///     project: "billing".into(),
    ///     template: "invoice".into(),
    ///     data: json!({}),
    ///     ..Default::default()
    /// }).await?);
    /// while let Some(chunk) = poll_fn(|cx| Pin::new(&mut stream).poll_next(cx)).await {
    ///     let chunk = chunk?;
    ///     # let _ = chunk;
    /// }
    /// # Ok(()) }
    /// ```
    pub async fn pdf_stream(&self, input: RenderInput) -> Result<PdfByteStream, Error> {
        let timeout = self.download_timeout(&input);
        let descriptor = self.document(input).await?;
        self.inner
            .stream_bytes(&descriptor.presigned_pdf_url, timeout)
            .await
    }

    /// The download's bound: the same value as the render's API attempts.
    fn download_timeout(&self, input: &RenderInput) -> Duration {
        input.timeout.unwrap_or(self.inner.config.timeout)
    }

    /// Render a PDF, store it server-side, and return a flat document
    /// descriptor. Like [`Self::pdf`] but skips the auto-download —
    /// the caller fetches the PDF via [`DocumentDescriptor::download_pdf`]
    /// (or stores `document_id` for later via Phase 4's `documents.get`).
    ///
    /// POSTs to `/v1/render`. Same wire endpoint as `pdf` — the difference is
    /// that `pdf` chains a second fetch.
    ///
    /// # Errors
    ///
    /// - [`Error::BadRequest`] when the input shape is invalid.
    /// - [`Error::Auth`] / [`Error::PermissionDenied`] on credential issues.
    /// - [`Error::NotFound`] when the project or template is not published in
    ///   the API key's environment (`PROJECT_NOT_FOUND`,
    ///   `PROJECT_NOT_IN_ENVIRONMENT`, `TEMPLATE_NOT_FOUND`).
    /// - [`Error::RateLimited`] when the tenant exceeds its quota.
    /// - [`Error::Api`] for any other 4xx/5xx after retries are exhausted —
    ///   e.g. `503 PUBLISH_IN_PROGRESS` while a publish holds the project.
    /// - [`Error::InvalidResponse`] when a 2xx answer's body is not JSON
    ///   (`invalid_response`, not retried).
    /// - [`Error::Internal`] when the response body is JSON but not a
    ///   `DocumentDescriptor`.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::{PoliPage, RenderInput};
    /// use serde_json::json;
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let doc = client.render.document(RenderInput {
    ///     project: "billing".into(),
    ///     template: "invoice".into(),
    ///     data: json!({}),
    ///     ..Default::default()
    /// }).await?;
    /// println!("stored as {} ({} pages)", doc.document_id, doc.page_count);
    /// let pdf = doc.download_pdf().await?;
    /// # let _ = pdf; Ok(()) }
    /// ```
    pub async fn document(&self, input: RenderInput) -> Result<DocumentDescriptor, Error> {
        let idempotency_key = input
            .idempotency_key
            .clone()
            .unwrap_or_else(auto_idempotency_key);
        let timeout_override = input.timeout;
        let raw: DocumentDescriptor = execute_post_json(
            &self.inner,
            "/v1/render",
            &input,
            Some(&idempotency_key),
            timeout_override,
        )
        .await?;
        Ok(attach_client(raw, Arc::clone(&self.inner)))
    }

    /// Render a paginated HTML preview of a template, without storing a
    /// document or a PDF. POSTs to `/v1/preview` with the same body as
    /// [`Self::document`] and returns the `text/html` answer with its
    /// `X-Document-Page-Count` header as a [`DocumentPreviewResult`]
    /// (`page_count` is `0` when the header is missing or unparseable).
    ///
    /// # Errors
    ///
    /// The same `Error::*` shape as [`Self::document`], with the same retry
    /// rules: `MISSING_DATA`, `PROJECT_REQUIRED_FOR_DOCUMENT` and
    /// `ENVIRONMENT_MISMATCH` (400), `PROJECT_NOT_IN_ENVIRONMENT` (404),
    /// `RATE_LIMIT_EXCEEDED` (429, retried).
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::{PoliPage, RenderInput};
    /// use serde_json::json;
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let preview = client.render.preview(RenderInput {
    ///     project: "billing".into(),
    ///     template: "invoice".into(),
    ///     data: json!({ "invoiceNumber": "INV-001" }),
    ///     ..Default::default()
    /// }).await?;
    /// println!("{} pages: {}", preview.page_count, preview.html.len());
    /// # Ok(()) }
    /// ```
    pub async fn preview(&self, input: RenderInput) -> Result<DocumentPreviewResult, Error> {
        let idempotency_key = input
            .idempotency_key
            .clone()
            .unwrap_or_else(auto_idempotency_key);
        let body = serde_json::to_value(&input).map_err(|e| Error::InvalidOptions {
            message: format!("could not serialize request body: {e}"),
        })?;
        let attempt = HttpAttempt {
            method: Method::POST,
            path: PATH_PREVIEW,
            body: Some(&body),
            idempotency_key: Some(&idempotency_key),
            timeout: input.timeout,
        };
        let resp = self.inner.execute(attempt).await?;
        preview_from_response(&resp, "render.preview")
    }
}

/// Crate-internal helper — POSTs a JSON body and deserialises the response.
async fn execute_post_json<B, T>(
    inner: &Arc<ClientInner>,
    path: &str,
    body: &B,
    idempotency_key: Option<&str>,
    timeout_override: Option<Duration>,
) -> Result<T, Error>
where
    B: serde::Serialize,
    T: serde::de::DeserializeOwned,
{
    let body_value = serde_json::to_value(body).map_err(|e| Error::InvalidOptions {
        message: format!("could not serialize request body: {e}"),
    })?;
    let attempt = HttpAttempt {
        method: Method::POST,
        path,
        body: Some(&body_value),
        idempotency_key,
        timeout: timeout_override,
    };
    let resp = inner.execute(attempt).await?;
    inner.decode_json(&resp, "response body")
}
