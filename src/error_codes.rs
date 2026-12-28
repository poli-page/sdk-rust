//! Wire-level error code constants: the API's, passed through verbatim (users
//! may still see codes not in this list), and those the SDK raises itself.
//! Two have no constant: `aborted` ([`Error::Aborted`](crate::Error::Aborted)),
//! as this SDK is not one of the contract's cancellation SDKs, and
//! `unknown_error`, for a JSON error body that names no code.
//!
//! `STORAGE_REQUIRED` was retired from the API and is intentionally absent.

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
/// The tenant's organization is scheduled for deletion (401). Not retried.
pub const ORGANIZATION_DELETION_SCHEDULED: &str = "ORGANIZATION_DELETION_SCHEDULED";
/// The account is scheduled for deletion (401). Not retried.
pub const ACCOUNT_DELETION_SCHEDULED: &str = "ACCOUNT_DELETION_SCHEDULED";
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
/// The environment does not exist (404). Not retried.
pub const ENVIRONMENT_NOT_FOUND: &str = "ENVIRONMENT_NOT_FOUND";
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

// --- Validation (400 / 413 / 422) ---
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
/// The document uses something the renderer does not support, named in the
/// message (422). Not retried.
pub const UNSUPPORTED_FEATURE: &str = "UNSUPPORTED_FEATURE";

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
/// Document storage failed (500). Retried like any 5xx.
pub const STORAGE_ERROR: &str = "STORAGE_ERROR";
/// The template's HTML is missing (500). Retried like any 5xx.
pub const TEMPLATE_HTML_MISSING: &str = "TEMPLATE_HTML_MISSING";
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

// --- Raised by the SDK ---
/// The client's options are invalid; no request is sent.
pub const INVALID_OPTIONS: &str = "invalid_options";
/// The request got no answer, or the answer broke off. Retried.
pub const NETWORK_ERROR: &str = "network_error";
/// An attempt outlasted the client's `timeout`. Retried.
pub const TIMEOUT: &str = "timeout";
/// The download of a document's PDF from storage failed. Not retried.
pub const DOWNLOAD_FAILED: &str = "DOWNLOAD_FAILED";
/// A 2xx answer whose body is not JSON. Not retried.
pub const INVALID_RESPONSE: &str = "invalid_response";
/// A local file could not be read or written. Not retried.
pub const IO_ERROR: &str = "io_error";

#[cfg(test)]
mod tests {
    // The set itself is the census's to check (tests/contract.rs), by value:
    // only the names are left.
    #[test]
    fn every_constant_is_named_after_its_code() {
        // `lines` reads a CRLF checkout too.
        let constants: Vec<(&str, &str)> = include_str!("error_codes.rs")
            .lines()
            .filter_map(|line| line.strip_prefix("pub const "))
            .map(|rest| rest.split_once(": &str = ").expect("const shape"))
            .collect();
        assert_ne!(constants.len(), 0);
        for (name, value) in constants {
            let value = value.trim_end_matches(';').trim_matches('"');
            assert_eq!(name, value.to_ascii_uppercase(), "constant {name}");
        }
    }
}
