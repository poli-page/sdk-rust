//! End-to-end wiremock coverage for the `documents` namespace.
//!
//! Ports the documentsGet / documentsPreview / documentsThumbnails /
//! documentsDelete describe blocks from
//! `sdk-node/tests/documents.test.ts`.

use std::time::Duration;

use poli_page::{PageFormat, PoliPage, ThumbnailFormat, ThumbnailOptions};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

// `async` kept so every call site reads `build_client(...).await` symmetrically
// with the namespace methods being tested — no real work happens inside.
#[allow(clippy::unused_async)]
async fn build_client(uri: String) -> PoliPage {
    PoliPage::builder()
        .api_key("pp_sandbox_x")
        .base_url(uri)
        .max_retries(0)
        .retry_delay(Duration::from_millis(1))
        .timeout(Duration::from_secs(2))
        .build()
        .expect("builder")
}

fn descriptor_wire(presigned_url: &str) -> serde_json::Value {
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
        "presignedPdfUrl": presigned_url,
        "expiresAt": "2026-04-30T20:00:22Z"
    })
}

// =============================================================================
// documents.get
// =============================================================================

#[tokio::test]
async fn get_fetches_v1_documents_id_and_returns_descriptor() {
    let server = MockServer::start().await;
    let presigned = format!("{}/presigned/x.pdf", server.uri());
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(descriptor_wire(&presigned)))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let doc = client.documents.get("doc_abc123").await.expect("get");
    assert_eq!(doc.document_id, "doc_abc123");
    assert_eq!(doc.template_slug.as_deref(), Some("invoice"));
    assert_eq!(doc.format, PageFormat::A4);
    assert_eq!(doc.environment, "live");
    assert_eq!(doc.presigned_pdf_url, presigned);
}

#[tokio::test]
async fn get_sends_no_request_body() {
    let server = MockServer::start().await;
    let presigned = format!("{}/x.pdf", server.uri());
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(descriptor_wire(&presigned)))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let _ = client.documents.get("doc_abc123").await.expect("get");
    let req = &server.received_requests().await.unwrap()[0];
    assert!(req.body.is_empty(), "GET sent a body: {:?}", req.body);
    // No idempotency-key on GETs either.
    assert!(req.headers.get("idempotency-key").is_none());
}

#[tokio::test]
async fn get_attaches_client_back_ref_so_download_pdf_succeeds() {
    let server = MockServer::start().await;
    let presigned = format!("{}/presigned/y.pdf", server.uri());
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(descriptor_wire(&presigned)))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/presigned/y.pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"%PDF-1.4 stub" as &[u8]))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let doc = client.documents.get("doc_abc123").await.expect("get");
    let bytes = doc.download_pdf().await.expect("download_pdf");
    assert_eq!(&bytes[..4], b"%PDF");
}

#[tokio::test]
async fn get_encodes_special_characters_in_id() {
    let server = MockServer::start().await;
    let presigned = format!("{}/x.pdf", server.uri());
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc%2Fwith%2Fslashes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(descriptor_wire(&presigned)))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let doc = client.documents.get("doc/with/slashes").await.expect("get");
    assert_eq!(doc.document_id, "doc_abc123");
}

#[tokio::test]
async fn get_reads_delete_after_and_storage_as_sent() {
    // (case, fields added to the wire, expected delete_after, expected storage)
    let cases = [
        (
            "ephemeral with a deletion date",
            json!({ "deleteAfter": "2026-12-27T10:00:00.000Z", "storage": "ephemeral" }),
            Some("2026-12-27T10:00:00.000Z"),
            "ephemeral",
        ),
        (
            "permanent with a null deletion date",
            json!({ "deleteAfter": null, "storage": "permanent" }),
            None,
            "permanent",
        ),
        (
            "an unknown storage value is kept as is",
            json!({ "deleteAfter": null, "storage": "archived" }),
            None,
            "archived",
        ),
        ("an API that sends neither field", json!({}), None, ""),
    ];
    for (case, fields, want_delete_after, want_storage) in cases {
        let server = MockServer::start().await;
        let mut wire = descriptor_wire(&format!("{}/x.pdf", server.uri()));
        for (key, value) in fields.as_object().expect("object") {
            wire[key] = value.clone();
        }
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(wire))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let doc = client.documents.get("doc_abc123").await.expect(case);
        assert_eq!(doc.delete_after.as_deref(), want_delete_after, "{case}");
        assert_eq!(doc.storage, want_storage, "{case}");
    }
}

// =============================================================================
// documents.preview
// =============================================================================

#[tokio::test]
async fn preview_returns_html_and_page_count_from_header() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123/preview"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html; charset=utf-8")
                .insert_header("x-document-page-count", "4")
                .set_body_string("<p>stored preview</p>"),
        )
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let result = client
        .documents
        .preview("doc_abc123")
        .await
        .expect("preview");
    assert_eq!(result.html, "<p>stored preview</p>");
    assert_eq!(result.page_count, 4);
}

#[tokio::test]
async fn preview_defaults_page_count_to_zero_when_header_missing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123/preview"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html; charset=utf-8")
                .set_body_string("<p>x</p>"),
        )
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let result = client
        .documents
        .preview("doc_abc123")
        .await
        .expect("preview");
    assert_eq!(result.page_count, 0);
}

#[tokio::test]
async fn preview_defaults_page_count_to_zero_when_header_unparseable() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123/preview"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html; charset=utf-8")
                .insert_header("x-document-page-count", "not-a-number")
                .set_body_string("<p>x</p>"),
        )
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let result = client
        .documents
        .preview("doc_abc123")
        .await
        .expect("preview");
    assert_eq!(result.page_count, 0);
}

#[tokio::test]
async fn preview_sends_no_request_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123/preview"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html; charset=utf-8")
                .insert_header("x-document-page-count", "1")
                .set_body_string("<p>x</p>"),
        )
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let _ = client
        .documents
        .preview("doc_abc123")
        .await
        .expect("preview");
    let req = &server.received_requests().await.unwrap()[0];
    assert!(req.body.is_empty());
}

#[tokio::test]
async fn preview_encodes_special_characters_in_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc%2Fwith%2Fslashes/preview"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html; charset=utf-8")
                .insert_header("x-document-page-count", "1")
                .set_body_string("<p>x</p>"),
        )
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let _ = client
        .documents
        .preview("doc/with/slashes")
        .await
        .expect("preview");
}

// =============================================================================
// documents.thumbnails
// =============================================================================

fn sample_thumb() -> serde_json::Value {
    json!({
        "page": 1,
        "width": 840,
        "height": 1188,
        "contentType": "image/png",
        "data": "iVBORw0KGgoAAAANSU="
    })
}

#[tokio::test]
async fn thumbnails_posts_with_options_wrapped_in_thumbnails_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "thumbnails": [sample_thumb()]
        })))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let _ = client
        .documents
        .thumbnails(
            "doc_abc123",
            Some(ThumbnailOptions {
                format: Some(ThumbnailFormat::Png),
                ..ThumbnailOptions::new().short_side(840)
            }),
        )
        .await
        .expect("thumbnails");
    let req = &server.received_requests().await.unwrap()[0];
    let body: serde_json::Value = req.body_json().expect("json body");
    assert_eq!(
        body,
        json!({ "thumbnails": { "shortSide": 840, "format": "png" } })
    );
}

#[tokio::test]
async fn thumbnails_forwards_all_options_inside_the_wrap() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "thumbnails": [] })))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let _ = client
        .documents
        .thumbnails(
            "doc_abc123",
            Some(ThumbnailOptions {
                short_side: Some(320),
                format: Some(ThumbnailFormat::Jpeg),
                quality: Some(85),
                pages: Some(vec![1, 2, 3]),
                ..ThumbnailOptions::new()
            }),
        )
        .await
        .expect("thumbnails");
    let req = &server.received_requests().await.unwrap()[0];
    let body: serde_json::Value = req.body_json().expect("json body");
    assert_eq!(
        body["thumbnails"],
        json!({ "shortSide": 320, "format": "jpeg", "quality": 85, "pages": [1, 2, 3] }),
    );
}

#[tokio::test]
async fn thumbnails_unwraps_response_envelope_and_returns_vec() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "thumbnails": [
                sample_thumb(),
                { "page": 2, "width": 840, "height": 1188, "contentType": "image/png", "data": "x=" }
            ]
        })))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let thumbs = client
        .documents
        .thumbnails("doc_abc123", None)
        .await
        .expect("thumbnails");
    assert_eq!(thumbs.len(), 2);
    assert_eq!(thumbs[0].page, 1);
    assert_eq!(thumbs[1].page, 2);
    assert_eq!(thumbs[0].content_type, "image/png");
}

#[tokio::test]
async fn thumbnails_encodes_special_characters_in_id() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc%2Fwith%2Fslashes/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "thumbnails": [] })))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let _ = client
        .documents
        .thumbnails("doc/with/slashes", None)
        .await
        .expect("thumbnails");
}

#[tokio::test]
async fn thumbnails_sends_auto_generated_idempotency_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "thumbnails": [] })))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let _ = client
        .documents
        .thumbnails("doc_abc123", None)
        .await
        .expect("thumbnails");
    let req = &server.received_requests().await.unwrap()[0];
    let idem = req
        .headers
        .get("idempotency-key")
        .expect("idempotency-key header");
    assert_eq!(idem.to_str().unwrap().len(), 36); // UUID v4
}

#[tokio::test]
async fn thumbnails_without_options_sends_an_empty_object() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "thumbnails": [] })))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    client
        .documents
        .thumbnails("doc_abc123", None)
        .await
        .expect("thumbnails");
    let req = &server.received_requests().await.unwrap()[0];
    let body: serde_json::Value = req.body_json().expect("json body");
    assert_eq!(body, json!({}));
}

#[tokio::test]
async fn thumbnails_with_no_option_set_sends_an_empty_object() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "thumbnails": [] })))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    client
        .documents
        .thumbnails("doc_abc123", Some(ThumbnailOptions::new()))
        .await
        .expect("thumbnails");
    let req = &server.received_requests().await.unwrap()[0];
    let body: serde_json::Value = req.body_json().expect("json body");
    assert_eq!(body, json!({}));
}

#[tokio::test]
async fn thumbnails_accepts_webp_and_forwards_out_of_range_values_unchecked() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/documents/doc_abc123/thumbnails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "thumbnails": [] })))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    client
        .documents
        .thumbnails(
            "doc_abc123",
            Some(ThumbnailOptions {
                format: Some(ThumbnailFormat::Webp),
                quality: Some(250),
                ..ThumbnailOptions::new().short_side(10)
            }),
        )
        .await
        .expect("thumbnails");
    let req = &server.received_requests().await.unwrap()[0];
    let body: serde_json::Value = req.body_json().expect("json body");
    assert_eq!(
        body,
        json!({ "thumbnails": { "shortSide": 10, "format": "webp", "quality": 250 } }),
    );
}

// =============================================================================
// documents.delete
// =============================================================================

#[tokio::test]
async fn delete_sends_delete_to_v1_documents_id_and_returns_unit() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v1/documents/doc_abc123"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let result = client.documents.delete("doc_abc123").await;
    assert!(result.is_ok());
    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(req.method.as_str(), "DELETE");
    assert_eq!(req.url.path(), "/v1/documents/doc_abc123");
    assert!(req.body.is_empty());
    // DELETE is naturally idempotent — no Idempotency-Key per spec §5.3.
    assert!(req.headers.get("idempotency-key").is_none());
}

#[tokio::test]
async fn delete_encodes_special_characters_in_id() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v1/documents/doc%2Fwith%2Fslashes"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let result = client.documents.delete("doc/with/slashes").await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn delete_resolves_on_204_for_an_already_deleted_document() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v1/documents/doc_abc123"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    client.documents.delete("doc_abc123").await.expect("delete");
    // The API answers 204 again on a re-delete: deletes are idempotent.
    client
        .documents
        .delete("doc_abc123")
        .await
        .expect("re-delete");
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn get_surfaces_document_gone_from_410() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/documents/doc_abc123"))
        .respond_with(ResponseTemplate::new(410).set_body_json(json!({
            "error": "DOCUMENT_GONE",
            "detail": "The document was deleted."
        })))
        .mount(&server)
        .await;
    let client = build_client(server.uri()).await;
    let err = client.documents.get("doc_abc123").await.expect_err("gone");
    assert!(matches!(err, poli_page::Error::Gone { .. }));
    assert_eq!(err.code(), poli_page::error_codes::DOCUMENT_GONE);
    assert_eq!(err.status(), Some(410));
}

#[allow(dead_code)]
fn _ensure_request_import_used(_: &Request) {}

// ---------------------------------------------------------------------------
// invalid_response: a 2xx whose body is not JSON
// ---------------------------------------------------------------------------

mod invalid_response {
    use std::error::Error as _;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A client that retries (so a retry would show) and records `on_error`.
    fn retrying_client(uri: String) -> (PoliPage, Arc<Mutex<Vec<String>>>) {
        let errors: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen = Arc::clone(&errors);
        let client = PoliPage::builder()
            .api_key("pp_sandbox_x")
            .base_url(uri)
            .max_retries(2)
            .retry_delay(Duration::from_millis(1))
            .timeout(Duration::from_secs(2))
            .on_error(move |e| seen.lock().unwrap().push(e.code().to_owned()))
            .build()
            .expect("builder");
        (client, errors)
    }

    fn html_200() -> ResponseTemplate {
        ResponseTemplate::new(200)
            .insert_header("content-type", "text/html")
            .insert_header("x-request-id", "req_invalid_response")
            .set_body_string("<html><body><h1>Welcome</h1></body></html>")
    }

    fn assert_invalid_response(err: &poli_page::Error, status: u16) {
        assert!(
            matches!(err, poli_page::Error::InvalidResponse { .. }),
            "{err:?}"
        );
        assert_eq!(err.code(), "invalid_response");
        let message = format!("Invalid response: HTTP {status} body is not JSON");
        assert_eq!(err.message(), message);
        assert_eq!(err.to_string(), message);
        // The error keeps the real 2xx; the payload answers 502.
        assert_eq!(err.status(), Some(status));
        assert_eq!(err.request_id(), Some("req_invalid_response"));
        assert!(!err.is_retryable());
        assert!(!err.is_network_error());
        assert!(!err.is_validation_error());
        let source = err.source().expect("the parse error is the source");
        assert!(source.is::<serde_json::Error>(), "{source:?}");
        let payload = serde_json::to_value(err.to_payload()).expect("payload");
        assert_eq!(
            payload,
            json!({
                "code": "invalid_response",
                "message": message,
                "status": 502,
                "requestId": "req_invalid_response",
            })
        );
    }

    async fn check(
        server: &MockServer,
        errors: &Arc<Mutex<Vec<String>>>,
        err: &poli_page::Error,
        status: u16,
    ) {
        assert_invalid_response(err, status);
        assert_eq!(
            server.received_requests().await.unwrap().len(),
            1,
            "never retried"
        );
        assert_eq!(*errors.lock().unwrap(), ["invalid_response"]);
    }

    #[tokio::test]
    async fn documents_get() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123"))
            .respond_with(html_200())
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let err = client.documents.get("doc_abc123").await.expect_err("html");
        check(&server, &errors, &err, 200).await;
    }

    #[tokio::test]
    async fn documents_thumbnails() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/documents/doc_abc123/thumbnails"))
            .respond_with(html_200())
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let err = client
            .documents
            .thumbnails("doc_abc123", None)
            .await
            .expect_err("html");
        check(&server, &errors, &err, 200).await;
    }

    #[tokio::test]
    async fn an_empty_body_and_any_2xx_status() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123"))
            .respond_with(
                ResponseTemplate::new(203).insert_header("x-request-id", "req_invalid_response"),
            )
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let err = client.documents.get("doc_abc123").await.expect_err("empty");
        check(&server, &errors, &err, 203).await;
    }

    #[tokio::test]
    async fn json_that_breaks_off_after_a_wrong_type_is_still_not_json() {
        // The descriptor's first field has the wrong type, and the body is
        // not JSON further on: the body, not the first error, decides.
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-request-id", "req_invalid_response")
                    .set_body_string(r#"{"documentId": 5, <html>"#),
            )
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let err = client
            .documents
            .get("doc_abc123")
            .await
            .expect_err("broken");
        check(&server, &errors, &err, 200).await;
    }

    #[tokio::test]
    async fn control_json_of_the_wrong_shape_is_internal_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "unexpected": true })))
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let err = client.documents.get("doc_abc123").await.expect_err("shape");
        assert_eq!(err.code(), "INTERNAL_ERROR", "{err:?}");
        assert_eq!(err.status(), Some(200));
        assert!(!err.is_retryable());
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
        assert_eq!(*errors.lock().unwrap(), ["INTERNAL_ERROR"]);
    }

    #[tokio::test]
    async fn control_preview_reads_html() {
        // documents.preview expects HTML: no invalid_response there.
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123/preview"))
            .respond_with(html_200().insert_header("x-document-page-count", "1"))
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let preview = client.documents.preview("doc_abc123").await.expect("html");
        assert_eq!(preview.page_count, 1);
        assert!(errors.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn render_document_and_render_pdf() {
        let render_input = || poli_page::RenderInput {
            project: "p".into(),
            template: "t".into(),
            data: json!({}),
            ..Default::default()
        };
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/render"))
            .respond_with(html_200())
            .mount(&server)
            .await;
        let (client, errors) = retrying_client(server.uri());
        let err = client
            .render
            .document(render_input())
            .await
            .expect_err("html");
        check(&server, &errors, &err, 200).await;
        server.reset().await;
        Mock::given(method("POST"))
            .and(path("/v1/render"))
            .respond_with(html_200())
            .mount(&server)
            .await;
        errors.lock().unwrap().clear();
        let err = client.render.pdf(render_input()).await.expect_err("html");
        check(&server, &errors, &err, 200).await;
    }
}

// =============================================================================
// documents.proof, documents.verify, verify_bytes, verify_file
// =============================================================================

mod integrity {
    use std::error::Error as _;
    use std::path::Path;

    use wiremock::matchers::body_json;

    use super::*;

    /// SHA-256 of the three ASCII bytes `abc`.
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    /// SHA-256 of zero bytes.
    const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn sha256_hex(data: &[u8]) -> String {
        let digest = ring::digest::digest(&ring::digest::SHA256, data);
        digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }

    fn proof_wire() -> serde_json::Value {
        json!({
            "jws": "eyJhbGciOiJFUzI1NiJ9.e30.c2ln",
            "proof": {
                "iss": "https://api.poli.page",
                "iat": 1_796_380_000,
                "type": "poli-page.document-proof",
                "version": 1,
                "document": {
                    "id": "doc_abc123",
                    "organizationId": "org_xyz",
                    "projectId": "proj_42",
                    "projectSlug": "billing",
                    "templateSlug": "invoice",
                    "environment": "sandbox",
                    "createdAt": "2026-09-29T09:45:22.000Z",
                    "pageCount": 2,
                    "sizeBytes": 38421,
                    "format": "A4",
                    "state": "available"
                },
                "hashes": {
                    "pdfSha256": ABC_SHA256,
                    "dataSha256": null,
                    "bundleHash": null
                },
                "engineVersion": "0.18.0"
            }
        })
    }

    fn matches_wire() -> serde_json::Value {
        json!({
            "matches": [{
                "documentId": "doc_abc123",
                "projectSlug": "billing",
                "templateSlug": "invoice",
                "environment": "sandbox",
                "createdAt": "2026-09-29T09:45:22.000Z",
                "state": "available"
            }]
        })
    }

    /// A server that answers `POST /v1/integrity/verify` for this hash only.
    async fn verify_server(sha256: &str) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/integrity/verify"))
            .and(body_json(json!({ "sha256": sha256 })))
            .respond_with(ResponseTemplate::new(200).set_body_json(matches_wire()))
            .mount(&server)
            .await;
        server
    }

    // --- documents.proof -----------------------------------------------------

    #[tokio::test]
    async fn proof_fetches_the_proof_and_returns_both_parts() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123/proof"))
            .respond_with(ResponseTemplate::new(200).set_body_json(proof_wire()))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let result = client.documents.proof("doc_abc123").await.expect("proof");
        assert_eq!(result.jws, "eyJhbGciOiJFUzI1NiJ9.e30.c2ln");
        let proof = result.proof;
        assert_eq!(proof.iss, "https://api.poli.page");
        assert_eq!(proof.iat, 1_796_380_000);
        assert_eq!(proof.proof_type, "poli-page.document-proof");
        assert_eq!(proof.version, 1);
        assert_eq!(proof.engine_version.as_deref(), Some("0.18.0"));
        assert_eq!(proof.document.id, "doc_abc123");
        assert_eq!(proof.document.organization_id, "org_xyz");
        assert_eq!(proof.document.project_id.as_deref(), Some("proj_42"));
        assert_eq!(proof.document.project_slug.as_deref(), Some("billing"));
        assert_eq!(proof.document.template_slug.as_deref(), Some("invoice"));
        assert_eq!(proof.document.environment, "sandbox");
        assert_eq!(proof.document.created_at, "2026-09-29T09:45:22.000Z");
        assert_eq!(proof.document.page_count, 2);
        assert_eq!(proof.document.size_bytes, 38421);
        assert_eq!(proof.document.format, "A4");
        assert_eq!(proof.document.state, "available");
        assert_eq!(proof.hashes.pdf_sha256, ABC_SHA256);
        assert!(proof.hashes.data_sha256.is_none());
        assert!(proof.hashes.bundle_hash.is_none());
        // A GET: no body, no idempotency key.
        let req = &server.received_requests().await.unwrap()[0];
        assert!(req.body.is_empty());
        assert!(req.headers.get("idempotency-key").is_none());
    }

    #[tokio::test]
    async fn proof_encodes_special_characters_in_id() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc%20a%2Fb/proof"))
            .respond_with(ResponseTemplate::new(200).set_body_json(proof_wire()))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        client.documents.proof("doc a/b").await.expect("proof");
    }

    #[tokio::test]
    async fn proof_keeps_unknown_values_and_drops_unknown_fields() {
        // A later proof layout: version 2, a state this SDK does not know,
        // and a field it does not model.
        let mut wire = proof_wire();
        wire["proof"]["version"] = json!(2);
        wire["proof"]["document"]["state"] = json!("sealed");
        wire["proof"]["seal"] = json!({ "ref": "seal_1" });
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123/proof"))
            .respond_with(ResponseTemplate::new(200).set_body_json(wire))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let result = client.documents.proof("doc_abc123").await.expect("proof");
        assert_eq!(result.proof.version, 2);
        assert_eq!(result.proof.document.state, "sealed");
    }

    #[tokio::test]
    async fn proof_on_a_200_that_is_not_json_is_invalid_response() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123/proof"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
            .mount(&server)
            .await;
        let client = PoliPage::builder()
            .api_key("pp_sandbox_x")
            .base_url(server.uri())
            .max_retries(2)
            .retry_delay(Duration::from_millis(1))
            .timeout(Duration::from_secs(2))
            .build()
            .expect("builder");
        let err = client
            .documents
            .proof("doc_abc123")
            .await
            .expect_err("not json");
        assert!(
            matches!(err, poli_page::Error::InvalidResponse { .. }),
            "{err:?}"
        );
        assert_eq!(err.code(), "invalid_response");
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn proof_not_available_is_not_found_and_not_retried() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/documents/doc_abc123/proof"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "error": "PROOF_NOT_AVAILABLE",
                "detail": "No hash was recorded for this document."
            })))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let err = client.documents.proof("doc_abc123").await.expect_err("404");
        assert_eq!(err.code(), poli_page::error_codes::PROOF_NOT_AVAILABLE);
        assert_eq!(err.status(), Some(404));
        assert!(!err.is_retryable());
    }

    // --- documents.verify ----------------------------------------------------

    #[tokio::test]
    async fn verify_posts_the_hash_and_returns_the_matches() {
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        let result = client.documents.verify(ABC_SHA256).await.expect("verify");
        assert_eq!(result.matches.len(), 1);
        let m = &result.matches[0];
        assert_eq!(m.document_id, "doc_abc123");
        assert_eq!(m.project_slug.as_deref(), Some("billing"));
        assert_eq!(m.template_slug.as_deref(), Some("invoice"));
        assert_eq!(m.environment, "sandbox");
        assert_eq!(m.created_at, "2026-09-29T09:45:22.000Z");
        assert_eq!(m.state, "available");
        // A POST: it carries an Idempotency-Key like every other POST.
        let req = &server.received_requests().await.unwrap()[0];
        assert!(req.headers.get("idempotency-key").is_some());
    }

    #[tokio::test]
    async fn verify_sends_the_value_as_given_without_validating_it() {
        // An uppercase or short value goes through: the API answers 400.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/integrity/verify"))
            .and(body_json(json!({ "sha256": "ABC" })))
            .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                "error": "VALIDATION_ERROR",
                "detail": "sha256 must be 64 lowercase hex characters"
            })))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let err = client.documents.verify("ABC").await.expect_err("400");
        assert_eq!(err.code(), poli_page::error_codes::VALIDATION_ERROR);
        assert_eq!(err.status(), Some(400));
    }

    #[tokio::test]
    async fn verify_with_no_match_is_an_empty_list() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/integrity/verify"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "matches": [] })))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let result = client
            .documents
            .verify(&"0".repeat(64))
            .await
            .expect("verify");
        assert!(result.matches.is_empty());
    }

    #[tokio::test]
    async fn verify_keeps_an_unknown_state() {
        let mut wire = matches_wire();
        wire["matches"][0]["state"] = json!("sealed");
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/integrity/verify"))
            .respond_with(ResponseTemplate::new(200).set_body_json(wire))
            .mount(&server)
            .await;
        let client = build_client(server.uri()).await;
        let result = client.documents.verify(ABC_SHA256).await.expect("verify");
        assert_eq!(result.matches[0].state, "sealed");
    }

    // --- documents.verify_bytes ----------------------------------------------

    #[tokio::test]
    async fn verify_bytes_sends_the_sha256_of_abc() {
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        let result = client
            .documents
            .verify_bytes(b"abc")
            .await
            .expect("verify_bytes");
        assert_eq!(result.matches.len(), 1);
        let req = &server.received_requests().await.unwrap()[0];
        assert_eq!(
            std::str::from_utf8(&req.body).unwrap(),
            format!(r#"{{"sha256":"{ABC_SHA256}"}}"#)
        );
    }

    #[tokio::test]
    async fn verify_bytes_of_zero_bytes_sends_the_sha256_of_nothing() {
        let server = verify_server(EMPTY_SHA256).await;
        let client = build_client(server.uri()).await;
        client
            .documents
            .verify_bytes(&[])
            .await
            .expect("verify_bytes");
    }

    #[tokio::test]
    async fn verify_bytes_hashes_only_the_slice_it_is_given() {
        // A slice of a larger buffer: the bytes around it are not hashed.
        let buffer = b"xxabcxx";
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        client
            .documents
            .verify_bytes(&buffer[2..5])
            .await
            .expect("verify_bytes");
    }

    #[tokio::test]
    async fn verify_bytes_accepts_a_vec_and_bytes() {
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        let vec: Vec<u8> = b"abc".to_vec();
        client.documents.verify_bytes(&vec).await.expect("vec");
        let bytes = bytes::Bytes::from_static(b"abc");
        client.documents.verify_bytes(&bytes).await.expect("bytes");
    }

    // --- documents.verify_file -----------------------------------------------

    /// The server received nothing.
    async fn assert_no_request(server: &MockServer) {
        assert!(
            server.received_requests().await.unwrap().is_empty(),
            "a request was sent"
        );
    }

    /// `io_error` for `target`, the path given to `verify_file`.
    async fn assert_read_error(err: &poli_page::Error, target: &Path, server: &MockServer) {
        assert!(matches!(err, poli_page::Error::Read { .. }), "{err:?}");
        assert_eq!(err.code(), "io_error");
        assert_eq!(err.status(), None);
        assert_eq!(err.request_id(), None);
        assert!(!err.is_retryable());
        assert!(err.message().starts_with("Failed to read file: "), "{err}");
        let source = err
            .source()
            .and_then(|s| s.downcast_ref::<std::io::Error>())
            .expect("the io::Error is the source");
        assert_eq!(
            err.message(),
            format!("Failed to read file: {}: {source}", target.display())
        );
        assert_no_request(server).await;
    }

    #[tokio::test]
    async fn verify_file_sends_the_sha256_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("abc.pdf");
        std::fs::write(&file, b"abc").unwrap();
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        let result = client
            .documents
            .verify_file(&file)
            .await
            .expect("verify_file");
        assert_eq!(result.matches.len(), 1);
        assert_eq!(result.matches[0].document_id, "doc_abc123");
        let req = &server.received_requests().await.unwrap()[0];
        assert_eq!(
            std::str::from_utf8(&req.body).unwrap(),
            format!(r#"{{"sha256":"{ABC_SHA256}"}}"#)
        );
    }

    #[tokio::test]
    async fn verify_file_accepts_str_and_pathbuf() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("abc.pdf");
        std::fs::write(&file, b"abc").unwrap();
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        client
            .documents
            .verify_file(file.to_str().unwrap())
            .await
            .expect("&str");
        client
            .documents
            .verify_file(file.clone())
            .await
            .expect("PathBuf");
    }

    #[tokio::test]
    async fn verify_file_of_an_empty_file_sends_the_sha256_of_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("empty.pdf");
        std::fs::write(&file, b"").unwrap();
        let server = verify_server(EMPTY_SHA256).await;
        let client = build_client(server.uri()).await;
        client
            .documents
            .verify_file(&file)
            .await
            .expect("verify_file");
    }

    #[tokio::test]
    async fn verify_file_reads_a_file_larger_than_one_chunk() {
        // 3 MiB + 7 bytes, a size that is no multiple of any chunk size.
        let data: Vec<u8> = (0..(3 * 1024 * 1024 + 7))
            .map(|i| (i % 251) as u8)
            .collect();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("big.pdf");
        std::fs::write(&file, &data).unwrap();
        let want = sha256_hex(&data);
        let server = verify_server(&want).await;
        let client = build_client(server.uri()).await;
        client
            .documents
            .verify_file(&file)
            .await
            .expect("verify_file");
    }

    #[tokio::test]
    async fn verify_file_of_a_missing_path_is_io_error_and_sends_no_request() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("missing.pdf");
        let server = MockServer::start().await;
        let client = build_client(server.uri()).await;
        let err = client
            .documents
            .verify_file(&file)
            .await
            .expect_err("missing");
        assert_read_error(&err, &file, &server).await;
        let source = err
            .source()
            .and_then(|s| s.downcast_ref::<std::io::Error>())
            .unwrap();
        assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn verify_file_of_a_directory_is_not_a_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let server = MockServer::start().await;
        let client = build_client(server.uri()).await;
        let err = client
            .documents
            .verify_file(dir.path())
            .await
            .expect_err("directory");
        assert_read_error(&err, dir.path(), &server).await;
        assert_eq!(
            err.message(),
            format!(
                "Failed to read file: {}: not a regular file",
                dir.path().display()
            )
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn verify_file_follows_a_symbolic_link_to_a_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("abc.pdf");
        std::fs::write(&file, b"abc").unwrap();
        let link = dir.path().join("link.pdf");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let server = verify_server(ABC_SHA256).await;
        let client = build_client(server.uri()).await;
        client
            .documents
            .verify_file(&link)
            .await
            .expect("verify_file through a link");
    }

    /// A FIFO is refused from its attributes, never opened: opening one
    /// blocks until a writer appears. The call is raced against a timer so
    /// that a hang fails the test instead of blocking the suite.
    #[cfg(unix)]
    #[tokio::test]
    async fn verify_file_of_a_fifo_is_refused_at_once_and_never_opened() {
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo");
        assert!(made.success(), "mkfifo failed");
        let server = MockServer::start().await;
        let client = build_client(server.uri()).await;
        let outcome = tokio::time::timeout(
            Duration::from_millis(1500),
            client.documents.verify_file(&fifo),
        )
        .await;
        let Ok(result) = outcome else {
            // Release the reader stuck in open(), so the runtime can end.
            let release = fifo.clone();
            std::thread::spawn(move || {
                let _ = std::fs::OpenOptions::new().write(true).open(release);
            });
            panic!("verify_file opened the FIFO and waited for a writer");
        };
        let err = result.expect_err("fifo");
        assert_read_error(&err, &fifo, &server).await;
        assert_eq!(
            err.message(),
            format!(
                "Failed to read file: {}: not a regular file",
                fifo.display()
            )
        );
    }
}
