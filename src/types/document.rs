//! `DocumentDescriptor` — the parsed wire shape returned by `render.document`
//! (and Phase 4's `documents.get`), plus a `download_pdf()` convenience.
//!
//! Spec §3.4.

use std::sync::Arc;

use bytes::Bytes;
use serde::{Deserialize, Serialize};

use crate::client::ClientInner;
use crate::types::page_format::{Orientation, PageFormat};
use crate::{Error, RenderMetadata};

/// A stored document returned by `client.render.document` and (in Phase 4)
/// `client.documents.get`.
///
/// Top-level fields are system-controlled by the API; `metadata` echoes any
/// caller-supplied key/value pairs from the render request.
/// [`DocumentDescriptor::download_pdf`] fetches the PDF bytes from
/// `presigned_pdf_url` on demand — the presigned URL has a ~15 minute TTL, so
/// expired URLs require a fresh `documents.get(id)` to re-mint.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDescriptor {
    /// Stable document identifier (e.g. `"doc_abc123"`).
    pub document_id: String,
    /// Owning organization (e.g. `"org_xyz"`).
    pub organization_id: String,
    /// Project ID — `None` for documents stored by the removed inline-HTML
    /// render mode.
    pub project_id: Option<String>,
    /// Project slug — same `None` rule.
    pub project_slug: Option<String>,
    /// Template ID — same `None` rule.
    pub template_id: Option<String>,
    /// Template slug — same `None` rule.
    pub template_slug: Option<String>,
    /// Name of the environment the document was rendered in — the API key's
    /// environment (e.g. `"sandbox"`, `"live"`, `"staging"`). An open set:
    /// any name the API returns is passed through unchanged.
    pub environment: String,
    /// API key ID that issued the render — useful for audit trails.
    pub api_key_id: Option<String>,
    /// Resolved page format (e.g. `A4`).
    pub format: PageFormat,
    /// Resolved orientation, when explicit.
    pub orientation: Option<Orientation>,
    /// Resolved BCP-47 locale.
    pub locale: Option<String>,
    /// Number of pages in the rendered PDF.
    pub page_count: u32,
    /// Size of the stored PDF in bytes.
    pub size_bytes: u64,
    /// SHA-256 of the stored PDF, 64 lowercase hex characters. `None` when
    /// the API sent none: an API older than 0.19, or a document with no
    /// recorded hash. Feed it to [`crate::Documents::proof`] or compare it
    /// with the hash of a file you hold.
    pub sha256: Option<String>,
    /// Creation timestamp (ISO 8601 string; not parsed — no `chrono` dep).
    pub created_at: String,
    /// Caller-supplied metadata, echoed back. Always non-`None` (defaults to
    /// an empty map when the server omits the field).
    #[serde(default)]
    pub metadata: RenderMetadata,
    /// Time-limited URL for the stored PDF. Use [`Self::download_pdf`] to fetch.
    pub presigned_pdf_url: String,
    /// Expiry timestamp for `presigned_pdf_url` (ISO 8601, not parsed).
    pub expires_at: String,
    /// When the API deletes the stored document (ISO 8601, not parsed).
    /// `None` for a permanent document, or from an API that sends no such
    /// field. The SDK never compares it with its own clock: a document that
    /// is gone comes back as the API's `410 DOCUMENT_GONE`.
    #[serde(default)]
    pub delete_after: Option<String>,
    /// How the document is stored: `"ephemeral"` (deleted at
    /// [`Self::delete_after`]) or `"permanent"`. An open set: any value the
    /// API returns is passed through unchanged. Empty when the API sent no
    /// such field.
    #[serde(default)]
    pub storage: String,
    /// What the render did without failing: a clipped element, a missing
    /// asset, a dropped font, a missing character. An empty list when the API
    /// reported nothing; `None` when it sent no such field (`documents.get`, or
    /// an older API).
    #[serde(default)]
    pub diagnostics: Option<Vec<Diagnostic>>,

    /// Back-reference to the parent client so [`Self::download_pdf`] can reuse
    /// its `reqwest::Client` (and the connection pool). Skipped by serde so
    /// the wire shape stays unchanged; populated by [`attach_client`] after
    /// deserialization.
    #[serde(skip)]
    pub(crate) client: Option<Arc<ClientInner>>,
}

impl DocumentDescriptor {
    /// Fetch the PDF bytes from [`Self::presigned_pdf_url`].
    ///
    /// The fetch is **unauthenticated** (the presigned URL carries its own
    /// signature) and **not subject to the SDK's retry policy** — expired or
    /// already-downloaded URLs return immediately rather than waiting on
    /// retry backoff. The client's `timeout` bounds the whole download, body
    /// included.
    ///
    /// # Errors
    ///
    /// - [`Error::Download`] on non-2xx response, network failure or timeout
    ///   from the presigned URL fetch.
    /// - [`Error::InvalidOptions`] when the descriptor lacks a client
    ///   back-reference (only happens if the caller manually constructed a
    ///   `DocumentDescriptor` via deserialization instead of obtaining it
    ///   from a client method).
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let doc = client.documents.get("doc_abc123").await?;
    /// let pdf = doc.download_pdf().await?;
    /// std::fs::write("invoice.pdf", &pdf)?;
    /// # Ok(()) }
    /// ```
    pub async fn download_pdf(&self) -> Result<Bytes, Error> {
        let client = self.client.as_ref().ok_or_else(|| Error::InvalidOptions {
            message: "DocumentDescriptor is missing its client back-reference \
                (was it deserialized outside an SDK method?)"
                .into(),
        })?;
        client
            .fetch_bytes(&self.presigned_pdf_url, client.config.timeout)
            .await
    }
}

/// One entry of [`DocumentDescriptor::diagnostics`]: something the render did
/// without failing.
///
/// `Serialize` writes these fields back under the API's camelCase keys, an
/// absent option left out. A field this SDK does not know is dropped.
///
/// `#[non_exhaustive]`: read the fields; a struct literal outside this crate
/// does not compile:
///
/// ```compile_fail,E0639
/// let _ = poli_page::Diagnostic {
///     kind: String::new(), message: String::new(), element_id: None, path: None,
/// };
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// What happened: `"clipped"`, `"missing-asset"`, `"dropped-font"`,
    /// `"missing-character"`, `"ignored-attribute"` or `"ignored-style"`. An
    /// open set: any value the API returns is passed through unchanged.
    pub kind: String,
    /// Human-readable description.
    pub message: String,
    /// The element concerned, sent for `"clipped"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_id: Option<String>,
    /// The file concerned, sent for `"missing-asset"` and `"dropped-font"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Attach a client back-reference to a freshly-deserialized descriptor.
/// Called by `render.document` (and Phase 4's `documents.*` methods) before
/// returning the descriptor to the caller.
pub(crate) fn attach_client(
    mut descriptor: DocumentDescriptor,
    client: Arc<ClientInner>,
) -> DocumentDescriptor {
    descriptor.client = Some(client);
    descriptor
}

/// Result of [`crate::Documents::preview`].
///
/// Assembled from the `text/html` response body plus the `X-Document-Page-Count`
/// header — `documents.preview` is the only SDK endpoint that returns
/// `text/html` directly (every other endpoint returns JSON or PDF bytes).
///
/// **Note**: the field is `page_count`, matching the deployed API's header
/// name — spec §5.5 / Node SDK commit `8523e13`.
#[derive(Debug, Clone)]
pub struct DocumentPreviewResult {
    /// The stored paginated HTML, exactly as the API returned it.
    pub html: String,
    /// Page count from the `X-Document-Page-Count` header. Defaults to `0`
    /// when the header is absent or unparseable (NaN-tolerant — Node behavior).
    pub page_count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_wire() -> serde_json::Value {
        json!({
            "documentId": "doc_abc123",
            "organizationId": "org_xyz",
            "projectId": "proj_42",
            "projectSlug": "billing",
            "templateId": "tpl_invoice_v1",
            "templateSlug": "invoice",
            "environment": "live",
            "apiKeyId": "key_live_abc",
            "format": "A4",
            "orientation": "portrait",
            "locale": "en-US",
            "pageCount": 2,
            "sizeBytes": 38421,
            "createdAt": "2026-04-30T19:45:22Z",
            "metadata": {},
            "presignedPdfUrl": "https://s3.example/x.pdf",
            "expiresAt": "2026-04-30T20:00:22Z"
        })
    }

    #[test]
    fn deserializes_full_descriptor_with_camel_case_renames() {
        let d: DocumentDescriptor = serde_json::from_value(sample_wire()).unwrap();
        assert_eq!(d.document_id, "doc_abc123");
        assert_eq!(d.organization_id, "org_xyz");
        assert_eq!(d.project_slug.as_deref(), Some("billing"));
        assert_eq!(d.template_slug.as_deref(), Some("invoice"));
        assert_eq!(d.environment, "live");
        assert_eq!(d.format, PageFormat::A4);
        assert_eq!(d.orientation, Some(Orientation::Portrait));
        assert_eq!(d.locale.as_deref(), Some("en-US"));
        assert_eq!(d.page_count, 2);
        assert_eq!(d.size_bytes, 38421);
        assert_eq!(d.presigned_pdf_url, "https://s3.example/x.pdf");
        assert!(d.metadata.is_empty());
        // Back-ref not attached yet — that's `attach_client`'s job.
        assert!(d.client.is_none());
    }

    #[test]
    fn sha256_is_read_when_present() {
        let mut wire = sample_wire();
        wire["sha256"] = json!("93e31154c364805a3ef8c904bc257f5ef77600c31b67d392704cd6e1e9cd0657");
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert_eq!(
            d.sha256.as_deref(),
            Some("93e31154c364805a3ef8c904bc257f5ef77600c31b67d392704cd6e1e9cd0657")
        );
    }

    #[test]
    fn a_null_sha256_is_read_as_none() {
        let mut wire = sample_wire();
        wire["sha256"] = json!(null);
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert!(d.sha256.is_none());
    }

    #[test]
    fn a_descriptor_with_no_sha256_key_is_read_as_none() {
        // An API older than 0.19 does not send the key at all.
        let wire = sample_wire();
        assert!(wire.get("sha256").is_none());
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert!(d.sha256.is_none());
    }

    #[test]
    fn deserializes_nullable_wire_fields_as_none() {
        // Documents stored by the removed inline mode carry null project/template IDs.
        let mut wire = sample_wire();
        let obj = wire.as_object_mut().unwrap();
        obj.insert("projectId".into(), json!(null));
        obj.insert("projectSlug".into(), json!(null));
        obj.insert("templateId".into(), json!(null));
        obj.insert("orientation".into(), json!(null));
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert!(d.project_id.is_none());
        assert!(d.project_slug.is_none());
        assert!(d.template_id.is_none());
        assert!(d.orientation.is_none());
    }

    #[test]
    fn environment_is_an_open_set_and_passes_any_name_through() {
        let mut wire = sample_wire();
        wire["environment"] = json!("staging");
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert_eq!(d.environment, "staging");
    }

    #[test]
    fn unknown_format_and_orientation_survive_deserialize_and_serialize() {
        // Spec §10: a value the API adds is kept verbatim, never dropped.
        let mut wire = sample_wire();
        wire["format"] = json!("Crown-Quarto");
        wire["orientation"] = json!("diagonal");
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert_eq!(d.format, PageFormat::Unknown("Crown-Quarto".into()));
        assert_eq!(d.orientation, Some(Orientation::Unknown("diagonal".into())));
        assert_eq!(
            serde_json::to_value(&d.format).unwrap(),
            json!("Crown-Quarto")
        );
        assert_eq!(
            serde_json::to_value(&d.orientation).unwrap(),
            json!("diagonal")
        );
        // And it goes back to the API unchanged in a render input.
        let input = crate::RenderInput {
            project: "p".into(),
            template: "t".into(),
            data: json!({}),
            format: Some(d.format.clone()),
            orientation: d.orientation.clone(),
            ..Default::default()
        };
        let sent = serde_json::to_value(&input).unwrap();
        assert_eq!(sent["format"], "Crown-Quarto");
        assert_eq!(sent["orientation"], "diagonal");
    }

    #[test]
    fn metadata_defaults_to_empty_when_field_omitted() {
        // Defense-in-depth: the server always echoes `{}`, but our parser
        // tolerates a missing `metadata` key per spec §3.4.
        let mut wire = sample_wire();
        wire.as_object_mut().unwrap().remove("metadata");
        let d: DocumentDescriptor = serde_json::from_value(wire).unwrap();
        assert!(d.metadata.is_empty());
    }

    #[tokio::test]
    async fn download_pdf_without_back_reference_errors_invalid_options() {
        let d: DocumentDescriptor = serde_json::from_value(sample_wire()).unwrap();
        let err = d.download_pdf().await.expect_err("no client");
        assert!(matches!(err, Error::InvalidOptions { .. }));
        assert!(err.to_string().contains("back-reference"));
    }
}
