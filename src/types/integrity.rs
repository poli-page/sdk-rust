//! The document integrity proof: the shapes `documents.proof` and
//! `documents.verify` answer with (sdk-specification.md §7.7 and §7.8).
//!
//! None of the values is validated. `state`, `proof_type` and `version` are
//! open sets (spec §10): a value the API adds comes back unchanged. A field
//! this SDK does not know is dropped; the [`DocumentProofResult::jws`] still
//! holds it.
//!
//! Every type here is `#[non_exhaustive]`: the API may add a field to the
//! proof, and the SDK may then add it here in a minor release. Read the
//! fields; a struct literal or an exhaustive pattern outside this crate does
//! not compile:
//!
//! ```compile_fail,E0639
//! let _ = poli_page::VerifyResult { matches: Vec::new() };
//! ```
//!
//! ```compile_fail,E0638
//! fn f(r: poli_page::DocumentProofResult) { let poli_page::DocumentProofResult { proof, jws } = r; }
//! ```
//!
//! ```compile_fail,E0638
//! fn f(p: poli_page::DocumentProof) {
//!     let poli_page::DocumentProof { iss, iat, proof_type, version, document, hashes, engine_version } = p;
//! }
//! ```
//!
//! ```compile_fail,E0638
//! fn f(d: poli_page::DocumentProofDocument) {
//!     let poli_page::DocumentProofDocument {
//!         id, organization_id, project_id, project_slug, template_slug, environment,
//!         created_at, page_count, size_bytes, format, state,
//!     } = d;
//! }
//! ```
//!
//! ```compile_fail,E0638
//! fn f(h: poli_page::DocumentProofHashes) {
//!     let poli_page::DocumentProofHashes { pdf_sha256, data_sha256, bundle_hash } = h;
//! }
//! ```
//!
//! ```compile_fail,E0638
//! fn f(m: poli_page::IntegrityMatch) {
//!     let poli_page::IntegrityMatch {
//!         document_id, project_slug, template_slug, environment, created_at, state,
//!     } = m;
//! }
//! ```

use serde::Deserialize;

/// The answer of [`crate::Documents::proof`]: the proof of a document's
/// generation and the same payload signed by Poli Page.
///
/// The SDK does not verify the signature and makes no JWKS call. To check it
/// offline, fetch `GET /.well-known/jwks.json` and verify [`Self::jws`]
/// (ES256) with a JOSE library.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct DocumentProofResult {
    /// The proof payload.
    pub proof: DocumentProof,
    /// The same payload, signed by Poli Page, as a compact JWS (ES256).
    pub jws: String,
}

/// The proof payload: what the API recorded when it generated the document.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct DocumentProof {
    /// Issuer of the proof.
    pub iss: String,
    /// Issue time, in seconds since the epoch.
    pub iat: u64,
    /// Kind of proof, `poli-page.document-proof` today. An open set.
    #[serde(rename = "type")]
    pub proof_type: String,
    /// Version of the payload layout, `1` today. Not checked: a later
    /// version is returned as it is.
    pub version: u32,
    /// The document the proof is about.
    pub document: DocumentProofDocument,
    /// The recorded hashes.
    pub hashes: DocumentProofHashes,
    /// Version of the rendering engine; `None` when it was not recorded.
    pub engine_version: Option<String>,
}

/// The document a [`DocumentProof`] is about.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct DocumentProofDocument {
    /// Document id.
    pub id: String,
    /// Owning organization.
    pub organization_id: String,
    /// Project id; `None` once the project is deleted or moved.
    pub project_id: Option<String>,
    /// Project slug.
    pub project_slug: Option<String>,
    /// Template slug.
    pub template_slug: Option<String>,
    /// Name of the environment the document was rendered in. An open set.
    pub environment: String,
    /// Render time (ISO 8601 string; not parsed).
    pub created_at: String,
    /// Number of pages.
    pub page_count: u32,
    /// PDF size in bytes.
    pub size_bytes: u64,
    /// Page format used. A plain string: any value the API sends.
    pub format: String,
    /// `available`, `deleted` or `expired` today; an open set, so a value
    /// this SDK does not know is returned unchanged.
    pub state: String,
}

/// The hashes recorded for a document.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct DocumentProofHashes {
    /// SHA-256 of the PDF, 64 lowercase hex characters.
    pub pdf_sha256: String,
    /// Hash of the render's `data` in canonical form, when recorded.
    pub data_sha256: Option<String>,
    /// Hash of the template bundle, when recorded.
    pub bundle_hash: Option<String>,
}

/// The answer of [`crate::Documents::verify`].
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct VerifyResult {
    /// The documents whose PDF has the hash, newest first. Empty when none
    /// does: no match is not an error.
    pub matches: Vec<IntegrityMatch>,
}

/// A document whose PDF has the hash that was verified.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct IntegrityMatch {
    /// Document id.
    pub document_id: String,
    /// Project slug; `None` once unknown.
    pub project_slug: Option<String>,
    /// Template slug; `None` once unknown.
    pub template_slug: Option<String>,
    /// Name of the environment the document was rendered in. An open set.
    pub environment: String,
    /// Render time (ISO 8601 string; not parsed).
    pub created_at: String,
    /// `available`, `deleted` or `expired` today; an open set, so a value
    /// this SDK does not know is returned unchanged.
    pub state: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn proof_wire() -> serde_json::Value {
        json!({
            "jws": "eyJhbGciOiJFUzI1NiJ9.e30.c2ln",
            "proof": {
                "iss": "https://api.poli.page",
                "iat": 1_796_380_000,
                "type": "poli-page.document-proof",
                "version": 1,
                "document": {
                    "id": "doc_1",
                    "organizationId": "org_1",
                    "projectId": null,
                    "projectSlug": null,
                    "templateSlug": null,
                    "environment": "sandbox",
                    "createdAt": "2026-09-29T09:45:22.000Z",
                    "pageCount": 2,
                    "sizeBytes": 38421,
                    "format": "A4",
                    "state": "deleted"
                },
                "hashes": {
                    "pdfSha256": "93e31154c364805a3ef8c904bc257f5ef77600c31b67d392704cd6e1e9cd0657",
                    "dataSha256": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                    "bundleHash": null
                },
                "engineVersion": null
            }
        })
    }

    #[test]
    fn reads_a_proof_with_null_fields() {
        let result: DocumentProofResult = serde_json::from_value(proof_wire()).unwrap();
        assert_eq!(result.jws, "eyJhbGciOiJFUzI1NiJ9.e30.c2ln");
        assert!(result.proof.engine_version.is_none());
        assert!(result.proof.document.project_id.is_none());
        assert!(result.proof.document.project_slug.is_none());
        assert!(result.proof.document.template_slug.is_none());
        assert_eq!(result.proof.document.state, "deleted");
        assert!(result.proof.hashes.data_sha256.is_some());
        assert!(result.proof.hashes.bundle_hash.is_none());
    }

    #[test]
    fn keeps_a_later_version_and_state_and_drops_unknown_fields() {
        let mut wire = proof_wire();
        wire["proof"]["version"] = json!(2);
        wire["proof"]["type"] = json!("poli-page.document-proof-v2");
        wire["proof"]["document"]["state"] = json!("sealed");
        wire["proof"]["seal"] = json!({ "ref": "seal_1" });
        wire["extra"] = json!(true);
        let result: DocumentProofResult = serde_json::from_value(wire).unwrap();
        assert_eq!(result.proof.version, 2);
        assert_eq!(result.proof.proof_type, "poli-page.document-proof-v2");
        assert_eq!(result.proof.document.state, "sealed");
    }

    #[test]
    fn reads_matches_with_an_unknown_state() {
        let wire = json!({
            "matches": [{
                "documentId": "doc_1",
                "projectSlug": null,
                "templateSlug": null,
                "environment": "eu-prod-2",
                "createdAt": "2026-09-29T09:45:22.000Z",
                "state": "sealed"
            }]
        });
        let result: VerifyResult = serde_json::from_value(wire).unwrap();
        assert_eq!(result.matches.len(), 1);
        assert_eq!(result.matches[0].state, "sealed");
        assert_eq!(result.matches[0].environment, "eu-prod-2");
        assert!(result.matches[0].project_slug.is_none());
    }
}
