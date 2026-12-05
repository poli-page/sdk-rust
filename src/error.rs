//! Single `Error` enum + predicate helpers + wire-level code constants.

use std::time::Duration;

/// Every fallible operation in this crate returns `Result<T, Error>`.
///
/// The variants split into two families:
///
/// - **Reserved (SDK-internal)** — `InvalidOptions`, `Connection`, `Timeout`,
///   `Aborted`, `Download`, `InvalidResponse`, `Io`, `Read`, `Internal`. Carry no API
///   `code`; the wire-level constant returned by [`Error::code`] is fixed per
///   variant (`"invalid_options"`, `"network_error"`, etc.).
/// - **API status** — `BadRequest`, `Auth`, `PermissionDenied`, `NotFound`,
///   `Gone`, `RateLimited`, `Api`. Carry the HTTP `status`, the wire
///   `code` field, the human `message`, and the `request_id` (when the
///   server returned one).
///
/// Pattern-matching is the idiomatic dispatch path
/// (`matches!(err, Error::Auth { .. })`); the [`is_auth_error`](Self::is_auth_error)
/// and friends are kept for cross-SDK spec parity.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    // --- Reserved (SDK-internal) variants ---
    /// Constructor / builder validation failed (e.g., empty `api_key`).
    /// Displays as its `message`: `apiKey is required` for a missing or
    /// empty key.
    #[error("{message}")]
    InvalidOptions {
        /// Human-readable explanation of what was invalid.
        message: String,
    },

    /// Underlying network failure — DNS, connection refused, TLS, a connection
    /// dropped before or while the answer was read, etc. Displays as its
    /// `message`, `Network request failed`.
    #[error("{message}")]
    Connection {
        /// Human-readable summary of the failure: `Network request failed`.
        message: String,
        /// The underlying `reqwest` / `hyper` error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    /// An attempt exceeded the client's per-attempt `timeout`. Displays as
    /// `Request timed out after <timeout in ms>ms`.
    #[error("Request timed out after {}ms", .timeout.as_millis())]
    Timeout {
        /// The bound that was hit: the client's per-attempt timeout, or, when
        /// a timeout of an injected `reqwest::Client` fired first, the time
        /// the attempt ran (whole milliseconds, at most the per-attempt
        /// timeout).
        timeout: Duration,
    },

    /// The in-flight future was dropped or externally cancelled. Never retried.
    #[error("Request was aborted")]
    Aborted,

    /// Presigned-URL download (the PDF second-hop fetch) failed. Never
    /// retried. Displays as its `message`.
    #[error("{message}")]
    Download {
        /// `Failed to download PDF: HTTP <status>` when the storage answered
        /// with a non-2xx status, `Failed to download PDF: network error`
        /// when it did not answer or the body failed while it was read, and
        /// `Failed to download PDF: timeout` when the download outlasted the
        /// client's `timeout`.
        message: String,
        /// The S3 response status, if the request reached the storage layer.
        status: Option<u16>,
        /// The underlying transport error, if any.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// A 2xx answer whose body is not JSON, from a method that expects JSON
    /// (`render.*`, `documents.get`, `documents.thumbnails`). Something
    /// between the SDK and the API (a proxy, a captive portal) answered, and
    /// it would answer the same way again: never retried. Displays as
    /// `Invalid response: HTTP <status> body is not JSON`.
    #[error("Invalid response: HTTP {status} body is not JSON")]
    InvalidResponse {
        /// The real 2xx status of the answer. [`Error::to_payload`] answers
        /// 502 instead, since an integration must not answer an error with
        /// a 2xx.
        status: u16,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The JSON parse error.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// [`crate::render_to_file`] could not write the file: the target is not
    /// a regular file or may not be written, or creating a parent directory,
    /// creating, writing or renaming the temporary file failed. Never
    /// retried, no status. The target file is left as it was. Displays as
    /// `Failed to write PDF: <path>: <the I/O error's own text>`.
    #[error("Failed to write PDF: {}: {source}", .path.display())]
    Io {
        /// The path the caller gave `render_to_file`.
        path: std::path::PathBuf,
        /// The I/O error.
        #[source]
        source: std::io::Error,
    },

    /// [`crate::Documents::verify_file`] could not read the file: the path
    /// does not exist, is not a regular file (a directory, a FIFO, a device,
    /// a socket), or could not be opened or read. Same wire code as
    /// [`Error::Io`] (`io_error`). Never retried, no status, and no request
    /// is sent. Displays as
    /// `Failed to read file: <path>: <the I/O error's own text>`.
    #[error("Failed to read file: {}: {source}", .path.display())]
    Read {
        /// The path the caller gave `verify_file`.
        path: std::path::PathBuf,
        /// The I/O error.
        #[source]
        source: std::io::Error,
    },

    /// SDK-side decode failure (a JSON answer of an unexpected shape, an HTML
    /// preview that is not UTF-8), or other "shouldn't happen" conditions.
    #[error("internal error: {message}")]
    Internal {
        /// Human-readable summary.
        message: String,
        /// HTTP status from the upstream response, if one was received.
        status: Option<u16>,
    },

    // --- API status variants ---
    /// 4xx validation / shape error returned by the API.
    #[error("bad request ({status}): {message}")]
    BadRequest {
        /// HTTP status code (typically 400 or 422).
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// 401 — authentication required or invalid credentials.
    #[error("authentication failed ({status}): {message}")]
    Auth {
        /// HTTP status code (401).
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// 403 — the credentials are valid but lack permission for the action.
    #[error("permission denied ({status}): {message}")]
    PermissionDenied {
        /// HTTP status code (403).
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// 404 — the requested resource doesn't exist.
    #[error("not found ({status}): {message}")]
    NotFound {
        /// HTTP status code (404).
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// 410 — the resource was deleted / no longer available.
    #[error("gone ({status}): {message}")]
    Gone {
        /// HTTP status code (410).
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// 429 — caller exceeded the rate limit.
    #[error("rate limited ({status}): {message}")]
    RateLimited {
        /// HTTP status code (429).
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// Catch-all for any 4xx or 5xx that doesn't match a more specific variant.
    #[error("API error ({status}): {message}")]
    Api {
        /// HTTP status code.
        status: u16,
        /// Wire-level error `code` field.
        code: String,
        /// Human-readable error message.
        message: String,
        /// `X-Request-Id` header from the response, if present.
        request_id: Option<String>,
        /// The error that broke the answer's body while it was read, when the
        /// code is `INTERNAL_ERROR` for that reason; `None` otherwise.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },
}

impl Clone for Error {
    /// Hand-rolled `Clone` so `RetryEvent` can carry an owned `Error`.
    ///
    /// The `Box<dyn std::error::Error + Send + Sync>` source on `Connection`,
    /// `Download`, `InvalidResponse` and the API variants is NOT `Clone` (the
    /// trait object holds whatever the original error was — `reqwest::Error`,
    /// `io::Error`, etc.), and neither is the `io::Error` of `Io`. The clone
    /// drops the source (`Io` keeps a copy with the same kind and text) —
    /// `message`, `code`, `status`, and `request_id` are preserved; the
    /// underlying chain isn't. Good enough for observability; users who need
    /// the source should inspect the original `Error` returned by the method
    /// call.
    // One arm per variant: splitting it would only scatter the list.
    #[allow(clippy::too_many_lines)]
    fn clone(&self) -> Self {
        // The API variants share their fields; the source is dropped.
        macro_rules! api {
            ($variant:ident, $status:ident, $code:ident, $message:ident, $request_id:ident) => {
                Error::$variant {
                    status: *$status,
                    code: $code.clone(),
                    message: $message.clone(),
                    request_id: $request_id.clone(),
                    source: None,
                }
            };
        }
        match self {
            Error::InvalidOptions { message } => Error::InvalidOptions {
                message: message.clone(),
            },
            Error::Connection { message, .. } => Error::Connection {
                message: message.clone(),
                source: format!("(source dropped on clone): {message}").into(),
            },
            Error::Timeout { timeout } => Error::Timeout { timeout: *timeout },
            Error::Aborted => Error::Aborted,
            Error::Download {
                message, status, ..
            } => Error::Download {
                message: message.clone(),
                status: *status,
                source: None,
            },
            Error::InvalidResponse {
                status, request_id, ..
            } => Error::InvalidResponse {
                status: *status,
                request_id: request_id.clone(),
                source: None,
            },
            Error::Io { path, source } => Error::Io {
                path: path.clone(),
                source: std::io::Error::new(source.kind(), source.to_string()),
            },
            Error::Read { path, source } => Error::Read {
                path: path.clone(),
                source: std::io::Error::new(source.kind(), source.to_string()),
            },
            Error::Internal { message, status } => Error::Internal {
                message: message.clone(),
                status: *status,
            },
            Error::BadRequest {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(BadRequest, status, code, message, request_id)
            }
            Error::Auth {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(Auth, status, code, message, request_id)
            }
            Error::PermissionDenied {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(PermissionDenied, status, code, message, request_id)
            }
            Error::NotFound {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(NotFound, status, code, message, request_id)
            }
            Error::Gone {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(Gone, status, code, message, request_id)
            }
            Error::RateLimited {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(RateLimited, status, code, message, request_id)
            }
            Error::Api {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                api!(Api, status, code, message, request_id)
            }
        }
    }
}

/// The codes a 429 or 5xx can carry that waiting cannot fix: the two quota
/// codes last until the monthly reset, `STORAGE_ACCESS_DENIED` until the
/// customer restores its bucket role. Never retried.
pub(crate) const NON_RETRYABLE_CODES: [&str; 3] = [
    error_codes::QUOTA_EXCEEDED,
    error_codes::OVERAGE_CAP_EXCEEDED,
    error_codes::STORAGE_ACCESS_DENIED,
];

impl Error {
    /// `true` when [`status`](Self::status) is 401 or 403. That
    /// covers `Auth`, `PermissionDenied` and a `Download` refused by the
    /// storage with 401 or 403.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::{Error, PoliPage, RenderInput};
    /// # async fn run(client: PoliPage, input: RenderInput) {
    /// if let Err(err) = client.render.pdf(input).await {
    ///     if err.is_auth_error() {
    ///         eprintln!("refresh credentials: {err}");
    ///     }
    /// }
    /// # }
    /// ```
    #[must_use]
    pub fn is_auth_error(&self) -> bool {
        matches!(self.status(), Some(401 | 403))
    }

    /// `true` when [`status`](Self::status) is 429 (`RateLimited`, or a
    /// `Download` the storage answered with 429).
    #[must_use]
    pub fn is_rate_limit_error(&self) -> bool {
        self.status() == Some(429)
    }

    /// `true` when [`status`](Self::status) is 400, the same in every Poli
    /// Page SDK. A 422 (an `Error::BadRequest` too) is not a
    /// validation error.
    #[must_use]
    pub fn is_validation_error(&self) -> bool {
        self.status() == Some(400)
    }

    /// `true` for `Connection` and `Timeout` — both indicate the request
    /// never produced a complete response.
    #[must_use]
    pub fn is_network_error(&self) -> bool {
        matches!(self, Error::Connection { .. } | Error::Timeout { .. })
    }

    /// `true` when the SDK retries this error: a network failure, a timeout,
    /// a 5xx or a 429, except `QUOTA_EXCEEDED`, `OVERAGE_CAP_EXCEEDED` and
    /// `STORAGE_ACCESS_DENIED`. Never for `Aborted`, `InvalidResponse`
    /// (`invalid_response`), `Io` or `Read` (`io_error`), and never for `Download`
    /// (`DOWNLOAD_FAILED`): the presigned-URL download is not retried,
    /// whatever the storage status.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Aborted
            | Error::Download { .. }
            | Error::InvalidResponse { .. }
            | Error::Io { .. }
            | Error::Read { .. }
            | Error::InvalidOptions { .. } => false,
            Error::Connection { .. } | Error::Timeout { .. } => true,
            _ => match self.status() {
                Some(s) if s >= 500 || s == 429 => !NON_RETRYABLE_CODES.contains(&self.code()),
                _ => false,
            },
        }
    }

    /// The human-readable explanation, without the variant prefix that
    /// `Display` adds to API errors. For the SDK-side variants it is the
    /// exact text every Poli Page SDK uses: `apiKey is required`, `Network
    /// request failed`, `Request timed out after <ms>ms`, `Request was
    /// aborted`, `Failed to download PDF: HTTP <status>`, `Failed to download
    /// PDF: network error`, `Failed to download PDF: timeout`, `Invalid
    /// response: HTTP <status> body is not JSON`, `Failed to write PDF:
    /// <reason>` or `Failed to read file: <reason>`. For API errors it is the body's `detail`, else `title`,
    /// else `message`, else `HTTP <status>`.
    #[must_use]
    pub fn message(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Error::InvalidOptions { message }
            | Error::Connection { message, .. }
            | Error::Download { message, .. }
            | Error::Internal { message, .. }
            | Error::BadRequest { message, .. }
            | Error::Auth { message, .. }
            | Error::PermissionDenied { message, .. }
            | Error::NotFound { message, .. }
            | Error::Gone { message, .. }
            | Error::RateLimited { message, .. }
            | Error::Api { message, .. } => std::borrow::Cow::Borrowed(message),
            Error::Timeout { .. }
            | Error::Aborted
            | Error::InvalidResponse { .. }
            | Error::Io { .. }
            | Error::Read { .. } => std::borrow::Cow::Owned(self.to_string()),
        }
    }

    /// The HTTP status code returned by the upstream API, if one was received.
    /// For `InvalidResponse` it is the real 2xx status.
    #[must_use]
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::InvalidResponse { status, .. }
            | Error::BadRequest { status, .. }
            | Error::Auth { status, .. }
            | Error::PermissionDenied { status, .. }
            | Error::NotFound { status, .. }
            | Error::Gone { status, .. }
            | Error::RateLimited { status, .. }
            | Error::Api { status, .. } => Some(*status),
            Error::Internal { status, .. } | Error::Download { status, .. } => *status,
            Error::InvalidOptions { .. }
            | Error::Connection { .. }
            | Error::Timeout { .. }
            | Error::Aborted
            | Error::Io { .. }
            | Error::Read { .. } => None,
        }
    }

    /// The wire-level error code. For reserved variants this is a fixed string
    /// (`"invalid_options"`, `"network_error"`, `"timeout"`, `"aborted"`,
    /// `"DOWNLOAD_FAILED"`, `"invalid_response"`, `"io_error"`,
    /// `"INTERNAL_ERROR"`); for API variants it's the `code` field returned
    /// by the server.
    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Error::InvalidOptions { .. } => "invalid_options",
            Error::Connection { .. } => "network_error",
            Error::Timeout { .. } => "timeout",
            Error::Aborted => "aborted",
            Error::Download { .. } => "DOWNLOAD_FAILED",
            Error::InvalidResponse { .. } => "invalid_response",
            Error::Io { .. } | Error::Read { .. } => "io_error",
            Error::Internal { .. } => "INTERNAL_ERROR",
            Error::BadRequest { code, .. }
            | Error::Auth { code, .. }
            | Error::PermissionDenied { code, .. }
            | Error::NotFound { code, .. }
            | Error::Gone { code, .. }
            | Error::RateLimited { code, .. }
            | Error::Api { code, .. } => code,
        }
    }

    /// The `X-Request-Id` value the server returned with this error, if any.
    /// Always `None` for the other SDK-internal variants (no upstream
    /// response); `InvalidResponse` keeps the one of the 2xx answer.
    #[must_use]
    pub fn request_id(&self) -> Option<&str> {
        match self {
            Error::InvalidResponse { request_id, .. }
            | Error::BadRequest { request_id, .. }
            | Error::Auth { request_id, .. }
            | Error::PermissionDenied { request_id, .. }
            | Error::NotFound { request_id, .. }
            | Error::Gone { request_id, .. }
            | Error::RateLimited { request_id, .. }
            | Error::Api { request_id, .. } => request_id.as_deref(),
            _ => None,
        }
    }

    /// Returns the canonical wire payload for framework integrations: the
    /// HTTP body an integration answers with.
    ///
    /// `status` surfaces 503 for `Connection`, 504 for `Timeout`, 502 for
    /// `InvalidResponse`, and the API status for status-bearing variants —
    /// independent of the [`Error::status`] accessor, which keeps returning
    /// `None` for transport variants and the real 2xx for `InvalidResponse`.
    /// The `message` is [`Error::message`] (the bare reason), not the
    /// prefixed `Display` form. `status` and `request_id` serialize as `null`
    /// when unknown.
    #[must_use]
    pub fn to_payload(&self) -> ErrorPayload {
        let status = match self {
            Error::Connection { .. } => Some(503),
            Error::Timeout { .. } => Some(504),
            Error::InvalidResponse { .. } => Some(502),
            _ => self.status(),
        };
        let message = self.message().into_owned();
        ErrorPayload {
            code: self.code().to_string(),
            message,
            status,
            request_id: self.request_id().map(str::to_string),
        }
    }
}

/// Canonical wire payload for framework integrations: exactly the JSON keys
/// `code`, `message`, `status` and `requestId`, the same in every Poli Page
/// SDK.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    /// Wire-level error code, verbatim from the API.
    pub code: String,
    /// Human-readable error message.
    pub message: String,
    /// HTTP status to surface on the wire. `None` is serialised as `null`.
    pub status: Option<u16>,
    /// Server-assigned request identifier, or `None`.
    pub request_id: Option<String>,
}

/// Wire-level error code constants. Pass-through verbatim from
/// the deployed API; users may still see codes not in this list.
///
/// `STORAGE_REQUIRED` was retired from the API and is intentionally absent.
pub mod error_codes {
    // --- Authentication and organization state (401 / 403) ---
    /// Returned when the request omits the `Authorization` header entirely.
    pub const MISSING_API_KEY: &str = "MISSING_API_KEY";
    /// The supplied API key is malformed or doesn't match any tenant.
    pub const INVALID_API_KEY: &str = "INVALID_API_KEY";
    /// The API key's expiry has passed (401). Not retried.
    pub const API_KEY_EXPIRED: &str = "API_KEY_EXPIRED";
    /// The credentials are valid but lack permission for the action.
    pub const FORBIDDEN: &str = "FORBIDDEN";
    /// The key is restricted to other projects than the one rendered (403).
    /// Not retried. Distinct from the playground's `400 PROJECT_NOT_ALLOWED`.
    pub const PROJECT_OUT_OF_SCOPE: &str = "PROJECT_OUT_OF_SCOPE";
    /// The caller's role on a restricted project is below what the call
    /// needs (403); the response body names `requiredRole`. Not retried.
    pub const PROJECT_ROLE_REQUIRED: &str = "PROJECT_ROLE_REQUIRED";
    /// Project-level access needs the Pro plan or above (403). Not retried.
    pub const PROJECT_ACCESS_REQUIRES_PRO: &str = "PROJECT_ACCESS_REQUIRES_PRO";
    /// The tenant's organization was cancelled.
    pub const ORGANIZATION_CANCELLED: &str = "ORGANIZATION_CANCELLED";
    /// The tenant's organization data was purged.
    pub const ORGANIZATION_PURGED: &str = "ORGANIZATION_PURGED";
    /// The organization is in its payment grace period (403).
    pub const ORGANIZATION_PAYMENT_GRACE: &str = "ORGANIZATION_PAYMENT_GRACE";
    /// The API key's environment is protected against this operation (403).
    pub const ENVIRONMENT_PROTECTED: &str = "ENVIRONMENT_PROTECTED";
    /// Thumbnails are not included in the organization's plan (403).
    pub const THUMBNAILS_NOT_AVAILABLE: &str = "THUMBNAILS_NOT_AVAILABLE";

    // --- Not found / gone (404 / 410) ---
    /// Generic 404 — no resource matched the request.
    pub const NOT_FOUND: &str = "NOT_FOUND";
    /// No project matches the requested slug (404).
    pub const PROJECT_NOT_FOUND: &str = "PROJECT_NOT_FOUND";
    /// The project exists but is not published in the API key's environment (404).
    pub const PROJECT_NOT_IN_ENVIRONMENT: &str = "PROJECT_NOT_IN_ENVIRONMENT";
    /// No template matches the requested slug in the published project (404).
    pub const TEMPLATE_NOT_FOUND: &str = "TEMPLATE_NOT_FOUND";
    /// The requested document ID doesn't exist.
    pub const DOCUMENT_NOT_FOUND: &str = "DOCUMENT_NOT_FOUND";
    /// The document existed but was deleted (410).
    pub const DOCUMENT_GONE: &str = "DOCUMENT_GONE";
    /// The document has no recorded hash, so no proof exists for it (404).
    /// Not retried.
    pub const PROOF_NOT_AVAILABLE: &str = "PROOF_NOT_AVAILABLE";

    // --- Validation (400 / 413) ---
    /// Request body failed schema validation (including unknown fields).
    pub const VALIDATION_ERROR: &str = "VALIDATION_ERROR";
    /// `data` field was omitted from a render request.
    pub const MISSING_DATA: &str = "MISSING_DATA";
    /// `template` slug missing from a render request.
    pub const MISSING_TEMPLATE_SLUG: &str = "MISSING_TEMPLATE_SLUG";
    /// Storing a document requires a `project` selector.
    pub const PROJECT_REQUIRED_FOR_DOCUMENT: &str = "PROJECT_REQUIRED_FOR_DOCUMENT";
    /// The request targets an environment other than the API key's (400).
    pub const ENVIRONMENT_MISMATCH: &str = "ENVIRONMENT_MISMATCH";
    /// The template failed to render with the supplied data (400).
    pub const TEMPLATE_ERROR: &str = "TEMPLATE_ERROR";
    /// The template, a partial or an SVG asset holds an injection attempt
    /// (400); `detail` names it. Not retried.
    pub const TEMPLATE_UNSAFE: &str = "TEMPLATE_UNSAFE";
    /// The render produced a document with no pages (400).
    pub const EMPTY_DOCUMENT: &str = "EMPTY_DOCUMENT";
    /// The render request body exceeds the size limit (413).
    pub const RENDER_BODY_TOO_LARGE: &str = "RENDER_BODY_TOO_LARGE";
    /// The rendered document exceeds the size limit (413).
    pub const DOCUMENT_TOO_LARGE: &str = "DOCUMENT_TOO_LARGE";

    // --- Quotas and rate limits (429) ---
    /// Tenant exceeded its plan quota.
    pub const QUOTA_EXCEEDED: &str = "QUOTA_EXCEEDED";
    /// Tenant exceeded its overage cap.
    pub const OVERAGE_CAP_EXCEEDED: &str = "OVERAGE_CAP_EXCEEDED";
    /// Too many requests in the rate-limit window (429). Retried.
    pub const RATE_LIMIT_EXCEEDED: &str = "RATE_LIMIT_EXCEEDED";

    // --- Server side (5xx) ---
    /// Generic 5xx — server-side internal failure.
    pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
    /// The API could not read or write document storage (502).
    pub const STORAGE_ACCESS_DENIED: &str = "STORAGE_ACCESS_DENIED";
    /// A publish holds the project in this environment (503, with
    /// `Retry-After`). Retried like any 5xx.
    pub const PUBLISH_IN_PROGRESS: &str = "PUBLISH_IN_PROGRESS";
    /// The organization is being migrated (503). Retried.
    pub const ORGANIZATION_MIGRATING: &str = "ORGANIZATION_MIGRATING";
    /// The API cannot sign the proof right now (503). Retried like any 5xx.
    pub const PROOF_SIGNING_UNAVAILABLE: &str = "PROOF_SIGNING_UNAVAILABLE";
    /// The render did not finish in time (504). Retried.
    pub const RENDER_TIMEOUT: &str = "RENDER_TIMEOUT";
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(status: u16) -> Error {
        Error::Api {
            status,
            code: "GENERIC".into(),
            message: "x".into(),
            request_id: Some("req_1".into()),
            source: None,
        }
    }

    fn auth() -> Error {
        Error::Auth {
            status: 401,
            code: error_codes::INVALID_API_KEY.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        }
    }

    fn perm() -> Error {
        Error::PermissionDenied {
            status: 403,
            code: error_codes::FORBIDDEN.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        }
    }

    fn rate() -> Error {
        Error::RateLimited {
            status: 429,
            code: error_codes::RATE_LIMIT_EXCEEDED.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        }
    }

    fn bad() -> Error {
        Error::BadRequest {
            status: 400,
            code: error_codes::VALIDATION_ERROR.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        }
    }

    fn conn() -> Error {
        Error::Connection {
            message: "dns".into(),
            source: Box::<dyn std::error::Error + Send + Sync>::from("inner"),
        }
    }

    fn timeout() -> Error {
        Error::Timeout {
            timeout: Duration::from_secs(60),
        }
    }

    // --- predicates ---

    #[test]
    fn is_auth_error_covers_401_and_403() {
        assert!(auth().is_auth_error());
        assert!(perm().is_auth_error());
        assert!(!api(500).is_auth_error());
        assert!(!rate().is_auth_error());
    }

    #[test]
    fn is_rate_limit_error_is_status_429() {
        assert!(rate().is_rate_limit_error());
        assert!(!auth().is_rate_limit_error());
        // Spec §8.1: the helpers read the status, whatever the variant.
        assert!(api(429).is_rate_limit_error());
        assert!(download(Some(429)).is_rate_limit_error());
    }

    #[test]
    fn is_validation_error_is_status_400_only() {
        assert!(bad().is_validation_error());
        assert!(api(400).is_validation_error());
        assert!(!api(404).is_validation_error());
        // A 422 is a `BadRequest`, but not a validation error (spec §8.1).
        let unprocessable = Error::BadRequest {
            status: 422,
            code: error_codes::VALIDATION_ERROR.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        };
        assert!(!unprocessable.is_validation_error());
    }

    #[test]
    fn is_auth_error_covers_a_download_refused_with_401_or_403() {
        assert!(download(Some(403)).is_auth_error());
        assert!(download(Some(401)).is_auth_error());
        assert!(!download(Some(404)).is_auth_error());
        assert!(!download(None).is_auth_error());
    }

    fn download(status: Option<u16>) -> Error {
        Error::Download {
            message: "Failed to download PDF: HTTP 503".into(),
            status,
            source: None,
        }
    }

    fn with_code(status: u16, code: &str) -> Error {
        Error::RateLimited {
            status,
            code: code.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        }
    }

    #[test]
    fn is_retryable_says_no_for_quota_overage_and_storage_access_denied() {
        // Spec §9.1, R-NONRETRY: waiting cannot fix them.
        assert!(!with_code(429, error_codes::QUOTA_EXCEEDED).is_retryable());
        assert!(!with_code(429, error_codes::OVERAGE_CAP_EXCEEDED).is_retryable());
        assert!(!with_code(502, error_codes::STORAGE_ACCESS_DENIED).is_retryable());
        assert!(with_code(429, error_codes::RATE_LIMIT_EXCEEDED).is_retryable());
        assert!(with_code(503, error_codes::PUBLISH_IN_PROGRESS).is_retryable());
    }

    #[test]
    fn is_retryable_is_false_for_download_failed_whatever_the_storage_status() {
        // R-DOWNLOAD: the presigned-URL download is never retried, so its
        // error is never retryable, even for a storage 503 or 429.
        for status in [None, Some(403), Some(429), Some(500), Some(502), Some(503)] {
            assert!(!download(status).is_retryable(), "status {status:?}");
        }
    }

    #[test]
    fn message_is_the_spec_text_for_sdk_side_errors() {
        assert_eq!(
            Error::Timeout {
                timeout: Duration::from_millis(150)
            }
            .message(),
            "Request timed out after 150ms"
        );
        assert_eq!(timeout().message(), "Request timed out after 60000ms");
        assert_eq!(Error::Aborted.message(), "Request was aborted");
        assert_eq!(
            download(Some(503)).message(),
            "Failed to download PDF: HTTP 503"
        );
        assert_eq!(api(500).message(), "x");
    }

    #[test]
    fn sdk_side_errors_display_as_their_message() {
        let invalid = Error::InvalidOptions {
            message: "apiKey is required".into(),
        };
        assert_eq!(invalid.to_string(), "apiKey is required");
        let conn = Error::Connection {
            message: "Network request failed".into(),
            source: Box::<dyn std::error::Error + Send + Sync>::from("inner"),
        };
        assert_eq!(conn.to_string(), "Network request failed");
        assert_eq!(timeout().to_string(), "Request timed out after 60000ms");
        assert_eq!(
            download(None).to_string(),
            "Failed to download PDF: HTTP 503"
        );
    }

    #[test]
    fn api_error_keeps_the_body_read_error_as_its_source() {
        use std::error::Error as _;
        let err = Error::Api {
            status: 503,
            code: error_codes::INTERNAL_ERROR.into(),
            message: "HTTP 503".into(),
            request_id: Some("req_1".into()),
            source: Some(Box::<dyn std::error::Error + Send + Sync>::from("cut off")),
        };
        assert_eq!(
            err.source().map(ToString::to_string).as_deref(),
            Some("cut off")
        );
        assert!(api(503).source().is_none());
        // A clone drops the source, keeping the rest.
        let cloned = err.clone();
        assert!(cloned.source().is_none());
        assert_eq!(cloned.request_id(), Some("req_1"));
    }

    #[test]
    fn is_network_error_covers_connection_and_timeout() {
        assert!(conn().is_network_error());
        assert!(timeout().is_network_error());
        assert!(!api(500).is_network_error());
        assert!(!Error::Aborted.is_network_error());
    }

    #[test]
    fn is_retryable_says_yes_for_5xx_and_429() {
        assert!(api(500).is_retryable());
        assert!(api(503).is_retryable());
        assert!(rate().is_retryable());
    }

    #[test]
    fn is_retryable_says_no_for_4xx_other_than_429() {
        assert!(!auth().is_retryable());
        assert!(!perm().is_retryable());
        assert!(!bad().is_retryable());
        assert!(!api(404).is_retryable());
    }

    #[test]
    fn api_key_expired_is_a_401_auth_error_and_not_retried() {
        let e = Error::Auth {
            status: 401,
            code: error_codes::API_KEY_EXPIRED.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        };
        assert_eq!(e.status(), Some(401));
        assert_eq!(e.code(), "API_KEY_EXPIRED");
        assert!(e.is_auth_error());
        assert!(!e.is_retryable());
    }

    #[test]
    fn project_out_of_scope_is_a_403_permission_error_and_not_retried() {
        let e = Error::PermissionDenied {
            status: 403,
            code: error_codes::PROJECT_OUT_OF_SCOPE.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        };
        assert_eq!(e.status(), Some(403));
        assert_eq!(e.code(), "PROJECT_OUT_OF_SCOPE");
        assert!(e.is_auth_error());
        assert!(!e.is_retryable());
    }

    #[test]
    fn project_role_required_is_a_403_permission_error_and_not_retried() {
        let e = Error::PermissionDenied {
            status: 403,
            code: error_codes::PROJECT_ROLE_REQUIRED.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        };
        assert_eq!(e.status(), Some(403));
        assert_eq!(e.code(), "PROJECT_ROLE_REQUIRED");
        assert!(e.is_auth_error());
        assert!(!e.is_retryable());
    }

    #[test]
    fn project_access_requires_pro_is_a_403_permission_error_and_not_retried() {
        let e = Error::PermissionDenied {
            status: 403,
            code: error_codes::PROJECT_ACCESS_REQUIRES_PRO.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        };
        assert_eq!(e.status(), Some(403));
        assert_eq!(e.code(), "PROJECT_ACCESS_REQUIRES_PRO");
        assert!(e.is_auth_error());
        assert!(!e.is_retryable());
    }

    #[test]
    fn is_retryable_says_yes_for_network_and_timeout() {
        assert!(conn().is_retryable());
        assert!(timeout().is_retryable());
    }

    #[test]
    fn is_retryable_says_no_for_aborted_even_when_network_ish() {
        assert!(!Error::Aborted.is_retryable());
    }

    // --- accessors ---

    #[test]
    fn status_extracts_for_api_variants_and_is_none_for_reserved() {
        assert_eq!(api(500).status(), Some(500));
        assert_eq!(auth().status(), Some(401));
        assert_eq!(perm().status(), Some(403));
        assert_eq!(rate().status(), Some(429));
        assert_eq!(bad().status(), Some(400));
        assert_eq!(conn().status(), None);
        assert_eq!(timeout().status(), None);
        assert_eq!(Error::Aborted.status(), None);
        assert_eq!(
            Error::InvalidOptions {
                message: "x".into()
            }
            .status(),
            None,
        );
    }

    #[test]
    fn status_for_download_and_internal_passes_through_option() {
        assert_eq!(
            Error::Download {
                message: "x".into(),
                status: Some(404),
                source: None,
            }
            .status(),
            Some(404),
        );
        assert_eq!(
            Error::Internal {
                message: "x".into(),
                status: None,
            }
            .status(),
            None,
        );
    }

    #[test]
    fn code_returns_fixed_string_for_reserved_variants() {
        assert_eq!(
            Error::InvalidOptions {
                message: "x".into()
            }
            .code(),
            "invalid_options",
        );
        assert_eq!(conn().code(), "network_error");
        assert_eq!(timeout().code(), "timeout");
        assert_eq!(Error::Aborted.code(), "aborted");
        assert_eq!(
            Error::Download {
                message: "x".into(),
                status: None,
                source: None,
            }
            .code(),
            "DOWNLOAD_FAILED",
        );
        assert_eq!(
            Error::Internal {
                message: "x".into(),
                status: None,
            }
            .code(),
            "INTERNAL_ERROR",
        );
    }

    #[test]
    fn code_returns_wire_code_for_api_variants() {
        assert_eq!(auth().code(), error_codes::INVALID_API_KEY);
        assert_eq!(perm().code(), error_codes::FORBIDDEN);
        assert_eq!(rate().code(), error_codes::RATE_LIMIT_EXCEEDED);
        assert_eq!(bad().code(), error_codes::VALIDATION_ERROR);
        assert_eq!(api(503).code(), "GENERIC");
    }

    #[test]
    fn request_id_present_only_when_server_returned_one() {
        assert_eq!(api(500).request_id(), Some("req_1"));
        assert_eq!(auth().request_id(), None);
        assert_eq!(conn().request_id(), None);
        assert_eq!(Error::Aborted.request_id(), None);
    }

    // --- Display impls (driven by thiserror's #[error("...")]) ---

    #[test]
    fn display_includes_status_for_api_variants() {
        assert!(api(500).to_string().contains("500"));
        assert!(auth().to_string().contains("401"));
    }

    #[test]
    fn display_for_aborted_is_the_spec_message() {
        assert_eq!(Error::Aborted.to_string(), "Request was aborted");
    }

    // --- to_payload ---

    #[test]
    fn to_payload_uses_api_status_for_status_bearing_variants() {
        let p = auth().to_payload();
        assert_eq!(p.status, Some(401));
        assert_eq!(p.code, error_codes::INVALID_API_KEY);
        assert_eq!(p.message, "x");
    }

    #[test]
    fn to_payload_uses_503_for_connection() {
        let p = conn().to_payload();
        assert_eq!(p.status, Some(503));
        // Error::status() attribute stays None for transport variants.
        assert_eq!(conn().status(), None);
    }

    #[test]
    fn to_payload_uses_504_for_timeout() {
        let p = timeout().to_payload();
        assert_eq!(p.status, Some(504));
        assert_eq!(timeout().status(), None);
    }

    #[test]
    fn to_payload_message_does_not_include_status_prefix() {
        // Bare reason — not the thiserror Display string ("API error (500): x").
        let p = api(500).to_payload();
        assert_eq!(p.message, "x");
    }

    // --- error_codes ---

    /// The 38 API codes of the contract, and nothing else.
    const CONTRACT_API_CODES: [&str; 38] = [
        "API_KEY_EXPIRED",
        "DOCUMENT_GONE",
        "DOCUMENT_NOT_FOUND",
        "DOCUMENT_TOO_LARGE",
        "EMPTY_DOCUMENT",
        "ENVIRONMENT_MISMATCH",
        "ENVIRONMENT_PROTECTED",
        "FORBIDDEN",
        "INTERNAL_ERROR",
        "INVALID_API_KEY",
        "MISSING_API_KEY",
        "MISSING_DATA",
        "MISSING_TEMPLATE_SLUG",
        "NOT_FOUND",
        "ORGANIZATION_CANCELLED",
        "ORGANIZATION_MIGRATING",
        "ORGANIZATION_PAYMENT_GRACE",
        "ORGANIZATION_PURGED",
        "OVERAGE_CAP_EXCEEDED",
        "PROJECT_ACCESS_REQUIRES_PRO",
        "PROJECT_NOT_FOUND",
        "PROJECT_NOT_IN_ENVIRONMENT",
        "PROJECT_OUT_OF_SCOPE",
        "PROJECT_REQUIRED_FOR_DOCUMENT",
        "PROJECT_ROLE_REQUIRED",
        "PROOF_NOT_AVAILABLE",
        "PROOF_SIGNING_UNAVAILABLE",
        "PUBLISH_IN_PROGRESS",
        "QUOTA_EXCEEDED",
        "RATE_LIMIT_EXCEEDED",
        "RENDER_BODY_TOO_LARGE",
        "RENDER_TIMEOUT",
        "STORAGE_ACCESS_DENIED",
        "TEMPLATE_ERROR",
        "TEMPLATE_NOT_FOUND",
        "TEMPLATE_UNSAFE",
        "THUMBNAILS_NOT_AVAILABLE",
        "VALIDATION_ERROR",
    ];

    /// `(name, value)` of every constant in the `error_codes` module of `src`, sorted.
    fn error_code_constants(src: &str) -> Vec<(&str, &str)> {
        let start = src
            .find("pub mod error_codes {")
            .expect("error_codes module");
        let module = &src[start..];
        // The first column-0 `}` closes the module; `\n}` also matches CRLF.
        let module = &module[..module.find("\n}").expect("module end")];
        let mut found: Vec<(&str, &str)> = module
            .lines()
            .filter_map(|line| line.trim().strip_prefix("pub const "))
            .map(|rest| {
                let (name, value) = rest.split_once(": &str = ").expect("const shape");
                (name, value.trim_end_matches(';').trim_matches('"'))
            })
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn error_code_constants_reads_a_crlf_checkout() {
        // A Windows checkout can turn the source into CRLF.
        let lf = include_str!("error.rs").replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(error_code_constants(&lf).len(), CONTRACT_API_CODES.len());
        assert_eq!(error_code_constants(&crlf), error_code_constants(&lf));
    }

    #[test]
    fn error_codes_module_holds_exactly_the_contract_api_codes() {
        // Read the constants from the source so a removed code that lingers,
        // or a new code that is not in the contract, fails here.
        let found = error_code_constants(include_str!("error.rs"));
        for (name, value) in &found {
            assert_eq!(name, value, "constant {name} must equal its own name");
        }
        let names: Vec<&str> = found.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, CONTRACT_API_CODES);
    }

    #[test]
    fn error_codes_new_in_the_environments_contract_are_exported() {
        assert_eq!(error_codes::PUBLISH_IN_PROGRESS, "PUBLISH_IN_PROGRESS");
        assert_eq!(error_codes::ENVIRONMENT_MISMATCH, "ENVIRONMENT_MISMATCH");
        assert_eq!(
            error_codes::PROJECT_NOT_IN_ENVIRONMENT,
            "PROJECT_NOT_IN_ENVIRONMENT"
        );
        assert_eq!(error_codes::TEMPLATE_NOT_FOUND, "TEMPLATE_NOT_FOUND");
        assert_eq!(error_codes::DOCUMENT_GONE, "DOCUMENT_GONE");
        assert_eq!(error_codes::ENVIRONMENT_PROTECTED, "ENVIRONMENT_PROTECTED");
        assert_eq!(
            error_codes::ORGANIZATION_PAYMENT_GRACE,
            "ORGANIZATION_PAYMENT_GRACE"
        );
        assert_eq!(error_codes::EMPTY_DOCUMENT, "EMPTY_DOCUMENT");
        assert_eq!(error_codes::STORAGE_ACCESS_DENIED, "STORAGE_ACCESS_DENIED");
        assert_eq!(
            error_codes::ORGANIZATION_MIGRATING,
            "ORGANIZATION_MIGRATING"
        );
        assert_eq!(error_codes::PROJECT_NOT_FOUND, "PROJECT_NOT_FOUND");
        assert_eq!(error_codes::TEMPLATE_ERROR, "TEMPLATE_ERROR");
        assert_eq!(
            error_codes::THUMBNAILS_NOT_AVAILABLE,
            "THUMBNAILS_NOT_AVAILABLE"
        );
        assert_eq!(error_codes::RATE_LIMIT_EXCEEDED, "RATE_LIMIT_EXCEEDED");
        assert_eq!(error_codes::RENDER_BODY_TOO_LARGE, "RENDER_BODY_TOO_LARGE");
        assert_eq!(error_codes::DOCUMENT_TOO_LARGE, "DOCUMENT_TOO_LARGE");
        assert_eq!(error_codes::RENDER_TIMEOUT, "RENDER_TIMEOUT");
    }

    #[test]
    fn error_codes_new_in_the_integrity_proof_are_exported() {
        assert_eq!(error_codes::PROOF_NOT_AVAILABLE, "PROOF_NOT_AVAILABLE");
        assert_eq!(
            error_codes::PROOF_SIGNING_UNAVAILABLE,
            "PROOF_SIGNING_UNAVAILABLE"
        );
        // 404 is not retried, 503 is, like any other 5xx.
        let proof = |status, code: &str| Error::Api {
            status,
            code: code.into(),
            message: "x".into(),
            request_id: None,
            source: None,
        };
        assert!(!proof(404, error_codes::PROOF_NOT_AVAILABLE).is_retryable());
        assert!(proof(503, error_codes::PROOF_SIGNING_UNAVAILABLE).is_retryable());
    }

    #[test]
    fn to_payload_writes_null_status_and_request_id_when_unknown() {
        // Spec §8.1: both keys are present, as null.
        let raw = serde_json::to_value(Error::Aborted.to_payload()).expect("serialise payload");
        assert_eq!(
            raw,
            serde_json::json!({
                "code": "aborted",
                "message": "Request was aborted",
                "status": null,
                "requestId": null,
            })
        );
        let raw = serde_json::to_value(timeout().to_payload()).expect("serialise payload");
        assert_eq!(raw["message"], "Request timed out after 60000ms");
        assert_eq!(raw["status"], 504);
        assert!(raw["requestId"].is_null());
    }

    fn invalid_response() -> Error {
        Error::InvalidResponse {
            status: 200,
            request_id: Some("req_1".into()),
            source: Some(Box::<dyn std::error::Error + Send + Sync>::from("not json")),
        }
    }

    fn io() -> Error {
        Error::Io {
            path: "out/invoice.pdf".into(),
            source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Permission denied"),
        }
    }

    #[test]
    fn invalid_response_keeps_its_2xx_and_answers_502_in_the_payload() {
        let err = invalid_response();
        assert_eq!(err.code(), "invalid_response");
        assert_eq!(err.message(), "Invalid response: HTTP 200 body is not JSON");
        assert_eq!(
            err.to_string(),
            "Invalid response: HTTP 200 body is not JSON"
        );
        assert_eq!(err.status(), Some(200));
        assert_eq!(err.request_id(), Some("req_1"));
        assert!(!err.is_retryable());
        assert!(!err.is_network_error());
        assert!(!err.is_auth_error());
        assert!(!err.is_validation_error());
        let p = err.to_payload();
        assert_eq!(p.status, Some(502));
        assert_eq!(err.status(), Some(200), "to_payload leaves the error alone");
        let cloned = err.clone();
        assert_eq!(cloned.status(), Some(200));
        assert_eq!(cloned.request_id(), Some("req_1"));
    }

    #[test]
    fn io_error_has_no_status_and_chains_the_io_error() {
        use std::error::Error as _;
        let err = io();
        assert_eq!(err.code(), "io_error");
        // The reason names the target, then gives the I/O error's text.
        let want = format!(
            "Failed to write PDF: {}: Permission denied",
            std::path::Path::new("out/invoice.pdf").display()
        );
        assert_eq!(err.message(), want);
        assert_eq!(err.to_string(), want);
        assert_eq!(err.status(), None);
        assert_eq!(err.request_id(), None);
        assert!(!err.is_retryable());
        assert!(!err.is_network_error());
        let source = err.source().expect("source");
        assert_eq!(
            source
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind),
            Some(std::io::ErrorKind::PermissionDenied)
        );
        assert_eq!(err.to_payload().status, None);
        // A clone keeps the kind and the text.
        let cloned = err.clone();
        assert_eq!(cloned.message(), err.message());
        assert!(cloned.source().is_some());
    }

    fn read() -> Error {
        Error::Read {
            path: "in/invoice.pdf".into(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "No such file"),
        }
    }

    #[test]
    fn read_error_is_io_error_with_no_status_and_chains_the_io_error() {
        use std::error::Error as _;
        let err = read();
        assert_eq!(err.code(), "io_error");
        // The message names the path as given, then the I/O error's text.
        let want = format!(
            "Failed to read file: {}: No such file",
            std::path::Path::new("in/invoice.pdf").display()
        );
        assert_eq!(err.message(), want);
        assert_eq!(err.to_string(), want);
        assert_eq!(err.status(), None);
        assert_eq!(err.request_id(), None);
        assert!(!err.is_retryable());
        assert!(!err.is_network_error());
        assert!(!err.is_auth_error());
        assert!(!err.is_validation_error());
        let source = err.source().expect("source");
        assert_eq!(
            source
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind),
            Some(std::io::ErrorKind::NotFound)
        );
        assert_eq!(err.to_payload().status, None);
        assert_eq!(err.to_payload().code, "io_error");
        // A clone keeps the kind and the text.
        let cloned = err.clone();
        assert_eq!(cloned.message(), err.message());
        assert!(matches!(cloned, Error::Read { .. }));
        assert!(cloned.source().is_some());
    }

    #[test]
    fn download_timeout_is_never_retryable() {
        let err = Error::Download {
            message: "Failed to download PDF: timeout".into(),
            status: None,
            source: None,
        };
        assert!(!err.is_retryable());
        assert!(!err.is_network_error());
        assert_eq!(err.to_payload().status, None);
    }

    #[test]
    fn to_payload_has_exactly_the_four_keys_for_every_variant() {
        let all = [
            Error::InvalidOptions {
                message: "apiKey is required".into(),
            },
            conn(),
            timeout(),
            Error::Aborted,
            download(Some(503)),
            invalid_response(),
            io(),
            read(),
            Error::Internal {
                message: "x".into(),
                status: Some(200),
            },
            bad(),
            auth(),
            perm(),
            rate(),
            api(500),
        ];
        for err in &all {
            let raw = serde_json::to_value(err.to_payload()).expect("serialise payload");
            let mut keys: Vec<&str> = raw
                .as_object()
                .expect("an object")
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, ["code", "message", "requestId", "status"], "{err:?}");
        }
    }

    #[test]
    fn to_payload_serializes_camel_case_request_id() {
        let p = api(500).to_payload();
        let raw = serde_json::to_value(&p).expect("serialise payload");
        assert!(raw.get("requestId").is_some(), "payload was {raw}");
        assert!(raw.get("request_id").is_none(), "payload was {raw}");
    }
}
