//! End-to-end wiremock coverage for the `auth` namespace (`auth.whoami`).

use std::time::Duration;

use poli_page::PoliPage;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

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

fn api_key_identity() -> serde_json::Value {
    json!({
        "auth": {
            "environment": "sandbox",
            "expiresAt": "2027-03-01T00:00:00.000Z",
            "keyType": "standard",
            "mode": "api-key",
            "projects": null,
            "role": null,
            "serviceAccount": null
        },
        "key": {
            "createdAt": "2026-09-29T10:00:00.000Z",
            "id": "3b9e1f2a-4c5d-4e6f-8a7b-9c0d1e2f3a4b",
            "lastUsedAt": null,
            "name": "Billing service",
            "prefix": "pp_sandbox_",
            "preview": "pp_sandbox_3f9a...d7e8"
        },
        "org": {
            "id": "0d646679-446f-47db-aa22-2b2ac4c1a2b7",
            "lifecycleStatus": "active",
            "name": "Acme",
            "slug": "acme",
            "tier": "pro"
        },
        "user": null
    })
}

#[tokio::test]
async fn whoami_gets_v1_me_and_returns_the_identity_of_the_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .and(header("authorization", "Bearer pp_sandbox_x"))
        .respond_with(ResponseTemplate::new(200).set_body_json(api_key_identity()))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let me = client.auth.whoami().await.expect("whoami");

    assert_eq!(me.auth.mode, "api-key");
    assert_eq!(me.auth.key_type.as_deref(), Some("standard"));
    assert_eq!(me.auth.environment.as_deref(), Some("sandbox"));
    assert_eq!(me.auth.role, None);
    assert_eq!(me.auth.projects, None);
    assert!(me.auth.service_account.is_none());
    let key = me.key.expect("key");
    assert_eq!(key.name, "Billing service");
    assert_eq!(key.prefix, "pp_sandbox_");
    assert_eq!(key.last_used_at, None);
    let org = me.org.expect("org");
    assert_eq!(org.slug, "acme");
    assert_eq!(org.tier, "pro");
    assert_eq!(org.lifecycle_status, "active");
    let requests = server.received_requests().await.expect("recorded");
    assert!(
        !requests[0].headers.contains_key("idempotency-key"),
        "a GET sends no idempotency key"
    );
}

#[tokio::test]
async fn whoami_reads_a_restricted_service_key() {
    let server = MockServer::start().await;
    let mut wire = api_key_identity();
    wire["auth"]["keyType"] = json!("service");
    wire["auth"]["role"] = json!("developer");
    wire["auth"]["projects"] = json!(["billing", "hr"]);
    wire["auth"]["serviceAccount"] = json!({ "id": "sa_1", "name": "CI" });
    wire["key"] = json!(null);
    wire["org"] = json!(null);
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(wire))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let me = client.auth.whoami().await.expect("whoami");

    assert_eq!(me.auth.role.as_deref(), Some("developer"));
    assert_eq!(
        me.auth.projects,
        Some(vec!["billing".to_owned(), "hr".to_owned()])
    );
    let account = me.auth.service_account.expect("service account");
    assert_eq!((account.id.as_str(), account.name.as_str()), ("sa_1", "CI"));
    assert!(me.key.is_none());
    assert!(me.org.is_none());
}

#[tokio::test]
async fn whoami_surfaces_the_api_error_code() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": "API_KEY_EXPIRED",
            "detail": "expired",
            "requestId": "req_1"
        })))
        .mount(&server)
        .await;

    let client = build_client(server.uri()).await;
    let err = client.auth.whoami().await.expect_err("401");
    assert_eq!(err.code(), "API_KEY_EXPIRED");
    assert!(err.is_auth_error());
}
