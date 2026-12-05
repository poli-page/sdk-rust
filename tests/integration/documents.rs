//! The document integrity proof against the deployed API.

use std::env;

use poli_page::{PoliPage, RenderInput};
use serde_json::json;

/// Default test target - the `getting-started` project's `welcome` template,
/// provisioned in every organization's sandbox. Override via
/// `POLI_PAGE_TEST_PROJECT` / `POLI_PAGE_TEST_TEMPLATE`.
const DEFAULT_PROJECT: &str = "getting-started";
const DEFAULT_TEMPLATE: &str = "welcome";

fn client() -> PoliPage {
    let key = env::var("POLI_PAGE_API_KEY").expect(
        "POLI_PAGE_API_KEY must be set to run integration tests \
         (these only run with --features integration --ignored)",
    );
    let mut builder = PoliPage::builder().api_key(key);
    if let Ok(base_url) = env::var("POLI_PAGE_TEST_BASE_URL") {
        builder = builder.base_url(base_url);
    }
    builder.build().expect("builder")
}

#[tokio::test]
#[ignore = "hits the deployed API - run with --ignored + POLI_PAGE_API_KEY set"]
async fn proof_and_verify_follow_a_render() {
    let client = client();
    let project =
        env::var("POLI_PAGE_TEST_PROJECT").unwrap_or_else(|_| DEFAULT_PROJECT.to_string());
    let template =
        env::var("POLI_PAGE_TEST_TEMPLATE").unwrap_or_else(|_| DEFAULT_TEMPLATE.to_string());

    let doc = client
        .render
        .document(RenderInput {
            project,
            template,
            data: json!({ "name": "World" }),
            ..Default::default()
        })
        .await
        .expect("render.document against the deployed API");

    // The proof carries the hash the descriptor announced, and a compact JWS.
    let result = client
        .documents
        .proof(&doc.document_id)
        .await
        .expect("documents.proof");
    assert_eq!(
        Some(result.proof.hashes.pdf_sha256.as_str()),
        doc.sha256.as_deref()
    );
    assert_eq!(result.jws.split('.').count(), 3, "a compact JWS");

    // The PDF, hashed here, matches the document that was rendered.
    let pdf = doc.download_pdf().await.expect("download_pdf");
    let found = client
        .documents
        .verify_bytes(&pdf)
        .await
        .expect("documents.verify_bytes");
    assert!(
        found
            .matches
            .iter()
            .any(|m| m.document_id == doc.document_id),
        "no match for {}: {:?}",
        doc.document_id,
        found.matches
    );

    // A hash no document has: no match, not an error.
    let none = client
        .documents
        .verify(&"0".repeat(64))
        .await
        .expect("documents.verify");
    assert!(none.matches.is_empty());

    client
        .documents
        .delete(&doc.document_id)
        .await
        .expect("delete");
}
