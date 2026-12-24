//! The Rust snippets of the README and of the docs pages listed in `PAGES` are
//! files under `examples/`. Each one is compiled here as a module and run
//! against a local mock of the API, and the pages show those files: a docs page
//! imports its file, and a README fence (GitHub cannot import one) repeats it
//! under an `<!-- example: … -->` comment.

// A module's `main` only builds the client from the environment and calls the
// function the tests below run against the mock.
#[allow(dead_code)]
#[path = "../examples/auth-whoami.rs"]
mod auth_whoami;
#[allow(dead_code)]
#[path = "../examples/docs/authentication.rs"]
mod authentication;
#[cfg(feature = "blocking")]
#[allow(dead_code)]
#[path = "../examples/docs/blocking-quick-start.rs"]
mod blocking_quick_start;
#[cfg(feature = "blocking")]
#[allow(dead_code)]
#[path = "../examples/docs/blocking-render.rs"]
mod blocking_render;
#[allow(dead_code)]
#[path = "../examples/docs/cancel-with-select.rs"]
mod cancel_with_select;
#[allow(dead_code)]
#[path = "../examples/docs/cancel-with-timeout.rs"]
mod cancel_with_timeout;
#[allow(dead_code)]
#[path = "../examples/docs/cancellation.rs"]
mod cancellation;
#[allow(dead_code)]
#[path = "../examples/docs/cancellation-program.rs"]
mod cancellation_program;
#[allow(dead_code)]
#[path = "../examples/docs/client-options.rs"]
mod client_options;
#[allow(dead_code)]
#[path = "../examples/docs/concurrent-renders.rs"]
mod concurrent_renders;
#[allow(dead_code)]
#[path = "../examples/docs/configuration.rs"]
mod configuration;
#[allow(dead_code)]
#[path = "../examples/docs/document-integrity.rs"]
mod document_integrity;
#[allow(dead_code)]
#[path = "../examples/docs/error-codes.rs"]
mod error_codes;
#[allow(dead_code)]
#[path = "../examples/docs/error-handling.rs"]
mod error_handling;
#[allow(dead_code)]
#[path = "../examples/docs/errors-enum.rs"]
mod errors_enum;
#[allow(dead_code)]
#[path = "../examples/docs/errors-rate-limit.rs"]
mod errors_rate_limit;
#[allow(dead_code)]
#[path = "../examples/docs/explicit-runtime.rs"]
mod explicit_runtime;
#[allow(dead_code)]
#[path = "../examples/docs/idempotency-key.rs"]
mod idempotency_key;
#[allow(dead_code)]
#[path = "../examples/docs/install.rs"]
mod install;
#[allow(dead_code)]
#[path = "../examples/docs/migration.rs"]
mod migration;
#[allow(dead_code)]
#[path = "../examples/docs/new-client.rs"]
mod new_client;
#[allow(dead_code)]
#[path = "../examples/docs/observability-hooks.rs"]
mod observability_hooks;
#[allow(dead_code)]
#[path = "../examples/docs/observability-program.rs"]
mod observability_program;
#[allow(dead_code)]
#[path = "../examples/docs/observability-tracing.rs"]
mod observability_tracing;
#[allow(dead_code)]
#[path = "../examples/docs/output-to-file.rs"]
mod output_to_file;
#[allow(dead_code)]
#[path = "../examples/docs/quick-start.rs"]
mod quick_start;
#[allow(dead_code)]
#[path = "../examples/docs/quick-start-to-file.rs"]
mod quick_start_to_file;
#[allow(dead_code)]
#[path = "../examples/render-document.rs"]
mod render_document;
#[allow(dead_code)]
#[path = "../examples/docs/render-input.rs"]
mod render_input;
#[allow(dead_code)]
#[path = "../examples/docs/render-modes.rs"]
mod render_modes;
#[allow(dead_code)]
#[path = "../examples/render-pdf.rs"]
mod render_pdf;
#[allow(dead_code)]
#[path = "../examples/render-pdf-stream.rs"]
mod render_pdf_stream;
#[allow(dead_code)]
#[path = "../examples/render-preview.rs"]
mod render_preview;
#[allow(dead_code)]
#[path = "../examples/render-to-file.rs"]
mod render_to_file;
#[allow(dead_code)]
#[path = "../examples/docs/retries-disabled.rs"]
mod retries_disabled;
#[allow(dead_code)]
#[path = "../examples/docs/retries-program.rs"]
mod retries_program;
#[allow(dead_code)]
#[path = "../examples/docs/stored-documents.rs"]
mod stored_documents;
#[allow(dead_code)]
#[path = "../examples/docs/tokio-main.rs"]
mod tokio_main;
#[allow(dead_code)]
#[path = "../examples/docs/tracing.rs"]
mod tracing;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use poli_page::{Error, PoliPage, PoliPageBuilder, RenderInput};
use regex::Regex;
use serde_json::json;
use tokio::sync::Notify;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// The pages of the docs site whose Rust comes from `examples/`. A page that is
/// not listed here is not checked.
const PAGES: [&str; 12] = [
    "docs/src/content/docs/concepts/async-runtime.mdx",
    "docs/src/content/docs/concepts/authentication.mdx",
    "docs/src/content/docs/concepts/configuration.mdx",
    "docs/src/content/docs/concepts/output-handling.mdx",
    "docs/src/content/docs/concepts/render-modes.mdx",
    "docs/src/content/docs/getting-started/install.mdx",
    "docs/src/content/docs/getting-started/quick-start.mdx",
    "docs/src/content/docs/production/cancellation.mdx",
    "docs/src/content/docs/production/errors.mdx",
    "docs/src/content/docs/production/observability.mdx",
    "docs/src/content/docs/production/retries-and-idempotency.mdx",
    "docs/src/content/docs/support/migration.mdx",
];

/// Every line a fence that is not Rust may hold. `X.Y` stands for a version.
const ALLOWED_LINES: [(&str, &str); 12] = [
    ("bash", "cargo add poli-page@X.Y serde_json"),
    ("bash", "cargo add tokio --features macros,rt-multi-thread"),
    ("bash", "cargo run --example demo"),
    ("bash", "export POLI_PAGE_API_KEY=pp_sandbox_x"),
    ("toml", "[dependencies]"),
    ("toml", r#"poli-page = "X.Y""#),
    ("toml", r#"poli-page  = "X.Y""#),
    ("toml", r#"serde_json = "1""#),
    (
        "toml",
        r#"tokio = { version = "1", features = ["macros", "rt-multi-thread"] }"#,
    ),
    (
        "toml",
        r#"tokio      = { version = "1", features = ["macros", "rt-multi-thread"] }"#,
    ),
    (
        "toml",
        r#"poli-page = { version = "X.Y", features = ["blocking"] }"#,
    ),
    (
        "text",
        r"^pp_(?=[a-z][a-z0-9-]{0,19}_)[a-z][a-z0-9]*(?:-[a-z0-9]+)*_[0-9a-f]{32}$",
    ),
];

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        // A Windows checkout ends lines with CRLF.
        .replace("\r\n", "\n")
}

struct Fence {
    line: usize,
    language: String,
    /// The file named by the `<!-- example: … -->` comment above the fence.
    example: Option<String>,
    body: String,
}

fn fences(markdown: &str) -> Vec<Fence> {
    let mut lines = markdown.lines().enumerate();
    let mut fences = Vec::new();
    let mut example = None;
    while let Some((index, line)) = lines.next() {
        let Some(info) = line.trim_start().strip_prefix("```") else {
            if let Some(comment) = line.strip_prefix("<!-- example: ") {
                example = comment.strip_suffix(" -->").map(str::to_owned);
            } else if !line.is_empty() {
                example = None;
            }
            continue;
        };
        let body = lines
            .by_ref()
            .map(|(_, line)| line)
            .take_while(|line| line.trim() != "```")
            .map(|line| format!("{line}\n"))
            .collect();
        fences.push(Fence {
            line: index + 1,
            language: info.split([',', ' ']).next().unwrap_or_default().to_owned(),
            example: example.take(),
            body,
        });
    }
    fences
}

/// The files under `examples/` a docs page imports and shows.
fn embedded(page: &str) -> Vec<String> {
    let text = read(page);
    let import = Regex::new(r"(?m)^import (\w+) from '@examples/([\w./-]+)\?raw';$").unwrap();
    let shown = Regex::new(r#"<Code code=\{(\w+)\} lang="rust" />"#).unwrap();

    let imported: BTreeSet<&str> = import
        .captures_iter(&text)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    let used: BTreeSet<&str> = shown
        .captures_iter(&text)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    assert_eq!(imported, used, "{page}: imported and shown examples differ");

    import
        .captures_iter(&text)
        .map(|c| format!("examples/{}", &c[2]))
        .collect()
}

/// A fence that is not Rust holds only allowed lines.
fn assert_allowed(file: &str, fence: &Fence) {
    let version = Regex::new(r"\d+\.\d+").unwrap();
    for line in fence.body.lines().filter(|line| !line.is_empty()) {
        let normalized = version.replace_all(line, "X.Y");
        assert!(
            ALLOWED_LINES.contains(&(fence.language.as_str(), &normalized)),
            "{file}:{}: this `{}` line is not on the allow-list: {line}",
            fence.line,
            fence.language,
        );
    }
}

#[test]
fn pages_hold_no_inline_rust() {
    for page in PAGES {
        for fence in fences(&read(page)) {
            assert!(
                !["rust", "rs"].contains(&fence.language.as_str()),
                "{page}:{}: inline Rust fence; move it to a file under examples/",
                fence.line,
            );
            assert_allowed(page, &fence);
        }
        assert!(!embedded(page).is_empty(), "{page}: shows no example");
    }
}

#[test]
fn readme_rust_fences_equal_their_files() {
    for fence in fences(&read("README.md")) {
        if fence.language != "rust" {
            assert_allowed("README.md", &fence);
            continue;
        }
        let file = fence.example.unwrap_or_else(|| {
            panic!(
                "README.md:{}: a Rust fence needs `<!-- example: … -->` above it",
                fence.line
            )
        });
        assert_eq!(
            fence.body,
            read(&file),
            "README.md:{}: the fence differs from {file}",
            fence.line,
        );
    }
}

/// What the pages show is compiled here, and no file of `examples/docs/` is
/// left unshown.
#[test]
fn shown_examples_are_the_compiled_ones() {
    let readme = fences(&read("README.md"));
    let shown: BTreeSet<String> = PAGES
        .iter()
        .flat_map(|page| embedded(page))
        .chain(readme.into_iter().filter_map(|fence| fence.example))
        .collect();

    let this_test = read("tests/docs.rs");
    for file in &shown {
        assert!(
            this_test.contains(&format!(r#"#[path = "../{file}"]"#)),
            "{file} is shown but not compiled by tests/docs.rs"
        );
    }

    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/docs");
    for entry in std::fs::read_dir(directory).expect("examples/docs") {
        let name = entry.expect("entry").file_name();
        let file = format!("examples/docs/{}", name.to_string_lossy());
        assert!(shown.contains(&file), "{file} is on no page");
    }
}

/// The SDK logs its requests at `debug`, which a default subscriber drops. A
/// shown `main` is not run here, so this reads the source.
#[test]
fn shown_examples_install_no_default_subscriber() {
    for file in PAGES.iter().flat_map(|page| embedded(page)) {
        assert!(
            !read(&file).contains("fmt::init()"),
            "{file}: a default subscriber hides the SDK's spans"
        );
    }
}

// ---------------------------------------------------------------------------
// The examples against a mock of the API
// ---------------------------------------------------------------------------

const API_KEY: &str = "pp_sandbox_00000000000000000000000000000000";
const PDF: &[u8] = b"%PDF-1.4 docs";

/// What the render-then-download methods send.
const RENDER_AND_DOWNLOAD: [&str; 2] = ["POST /v1/render", "GET /pdf"];

async fn mount(server: &MockServer, verb: &str, route: &str, response: ResponseTemplate) {
    Mock::given(method(verb))
        .and(path(route))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// Answers every route the examples call.
async fn api() -> MockServer {
    let server = MockServer::start().await;
    let descriptor = json!({
        "documentId": "doc_abc123",
        "organizationId": "org_xyz",
        "environment": "sandbox",
        "format": "A4",
        "pageCount": 1,
        "sizeBytes": PDF.len(),
        "createdAt": "2026-04-30T19:45:22Z",
        "presignedPdfUrl": format!("{}/pdf", server.uri()),
        "expiresAt": "2026-04-30T20:00:22Z",
    });
    mount(&server, "POST", "/v1/render", ok(descriptor.clone())).await;
    let pdf = ResponseTemplate::new(200).set_body_bytes(PDF);
    mount(&server, "GET", "/pdf", pdf).await;
    Mock::given(method("GET"))
        .and(path_regex("^/v1/documents/[^/]+$"))
        .respond_with(ok(descriptor))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path_regex("^/v1/documents/[^/]+$"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let thumbnail = json!({
        "page": 1, "width": 320, "height": 452,
        "contentType": "image/jpeg", "data": "AA==",
    });
    mount(
        &server,
        "POST",
        "/v1/documents/doc_abc123/thumbnails",
        ok(json!({ "thumbnails": [thumbnail] })),
    )
    .await;
    let proof = json!({
        "proof": {
            "iss": "https://api.poli.page",
            "iat": 1,
            "type": "document",
            "version": 1,
            "document": {
                "id": "doc_abc123",
                "organizationId": "org_xyz",
                "environment": "sandbox",
                "createdAt": "2026-04-30T19:45:22Z",
                "pageCount": 1,
                "sizeBytes": PDF.len(),
                "format": "A4",
                "state": "available",
            },
            "hashes": { "pdfSha256": "00" },
        },
        "jws": "header.payload.signature",
    });
    mount(&server, "GET", "/v1/documents/doc_abc123/proof", ok(proof)).await;
    let matches = json!({ "matches": [] });
    mount(&server, "POST", "/v1/integrity/verify", ok(matches)).await;
    let identity = json!({
        "auth": { "mode": "api-key", "environment": "sandbox" },
        "org": {
            "id": "org_xyz", "slug": "acme", "name": "Acme",
            "tier": "free", "lifecycleStatus": "active",
        },
    });
    mount(&server, "GET", "/v1/me", ok(identity)).await;
    let preview = ResponseTemplate::new(200)
        .insert_header("x-document-page-count", "1")
        .set_body_raw("<p>INV-001</p>", "text/html");
    mount(&server, "POST", "/v1/preview", preview).await;
    server
}

/// A server for a test that runs outside a runtime.
fn api_sync() -> (tokio::runtime::Runtime, MockServer) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(api());
    (runtime, server)
}

/// Refuses every render; a retry may follow at once.
async fn failing_api(status: u16, code: &str) -> MockServer {
    let server = MockServer::start().await;
    let refusal = ResponseTemplate::new(status)
        .insert_header("Retry-After", "0")
        .set_body_json(json!({ "error": code }));
    mount(&server, "POST", "/v1/render", refusal).await;
    server
}

/// Answers a render too late for any deadline an example sets.
async fn slow_api() -> MockServer {
    let server = MockServer::start().await;
    let late = ResponseTemplate::new(500).set_delay(Duration::from_secs(60));
    mount(&server, "POST", "/v1/render", late).await;
    server
}

fn builder(server: &MockServer) -> PoliPageBuilder {
    PoliPage::builder().api_key(API_KEY).base_url(server.uri())
}

fn client(server: &MockServer) -> PoliPage {
    builder(server).max_retries(0).build().unwrap()
}

/// The requests the server received, as `METHOD /path`.
async fn requests(server: &MockServer) -> Vec<String> {
    let received = server.received_requests().await.unwrap();
    received
        .iter()
        .map(|r| format!("{} {}", r.method, r.url.path()))
        .collect()
}

fn input() -> RenderInput {
    RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({}),
        ..Default::default()
    }
}

/// For the examples that read the key from the environment.
fn set_api_key() {
    static SET: std::sync::Once = std::sync::Once::new();
    SET.call_once(|| std::env::set_var("POLI_PAGE_API_KEY", API_KEY));
}

/// The examples read and write relative paths. A test that runs one holds this
/// lock, in a scratch directory under `target/`.
static SCRATCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn enter_scratch_dir() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs");
    std::fs::create_dir_all(&directory).unwrap();
    std::env::set_current_dir(directory).unwrap();
}

async fn scratch() -> tokio::sync::MutexGuard<'static, ()> {
    let guard = SCRATCH.lock().await;
    enter_scratch_dir();
    guard
}

/// Removes `file`, so that what is read back is what the example wrote.
fn forget(file: &str) {
    let _ = std::fs::remove_file(file);
}

#[tokio::test]
async fn quick_start_writes_the_pdf() {
    let _scratch = scratch().await;
    let server = api().await;
    forget("welcome.pdf");

    quick_start::render_welcome(&client(&server)).await.unwrap();

    assert_eq!(std::fs::read("welcome.pdf").unwrap(), PDF);
    assert_eq!(requests(&server).await, RENDER_AND_DOWNLOAD);
}

#[tokio::test]
async fn quick_start_to_file_writes_the_pdf() {
    let _scratch = scratch().await;
    let server = api().await;
    forget("welcome.pdf");

    quick_start_to_file::save_welcome(&client(&server))
        .await
        .unwrap();

    assert_eq!(std::fs::read("welcome.pdf").unwrap(), PDF);
}

#[tokio::test]
async fn migration_example_writes_the_pdf() {
    let _scratch = scratch().await;
    let server = api().await;
    forget("welcome.pdf");

    migration::render_welcome(&client(&server)).await.unwrap();

    assert_eq!(std::fs::read("welcome.pdf").unwrap(), PDF);
}

#[tokio::test]
async fn render_to_file_writes_the_pdf() {
    let _scratch = scratch().await;
    let server = api().await;
    forget("invoices/INV-001.pdf");

    render_to_file::save_invoice(&client(&server))
        .await
        .unwrap();

    assert_eq!(std::fs::read("invoices/INV-001.pdf").unwrap(), PDF);
}

#[tokio::test]
async fn output_to_file_writes_the_pdf() {
    let _scratch = scratch().await;
    let server = api().await;
    forget("out.pdf");

    output_to_file::save_pdf(&client(&server), input())
        .await
        .unwrap();

    assert_eq!(std::fs::read("out.pdf").unwrap(), PDF);
}

#[tokio::test]
async fn render_pdf_and_stream_receive_the_whole_pdf() {
    let server = api().await;
    let client = client(&server);

    let size = render_pdf::render_invoice(&client).await.unwrap();
    let streamed = render_pdf_stream::stream_invoice(&client).await.unwrap();

    assert_eq!((size, streamed), (PDF.len(), PDF.len()));
}

#[tokio::test]
async fn render_document_downloads_what_it_stored() {
    let server = api().await;

    render_document::store_invoice(&client(&server))
        .await
        .unwrap();

    assert_eq!(requests(&server).await, RENDER_AND_DOWNLOAD);
}

#[tokio::test]
async fn render_preview_reads_the_page_count() {
    let server = api().await;

    let pages = render_preview::preview_invoice(&client(&server))
        .await
        .unwrap();

    assert_eq!(pages, 1);
    assert_eq!(requests(&server).await, ["POST /v1/preview"]);
}

#[tokio::test]
async fn auth_whoami_asks_for_the_identity() {
    let server = api().await;

    auth_whoami::show_identity(&client(&server)).await.unwrap();

    assert_eq!(requests(&server).await, ["GET /v1/me"]);
}

#[tokio::test]
async fn render_modes_stores_a_document() {
    let server = api().await;

    render_modes::render_welcome_document(&client(&server))
        .await
        .unwrap();

    assert_eq!(requests(&server).await, ["POST /v1/render"]);
}

#[tokio::test]
async fn render_input_sends_its_idempotency_key() {
    let server = api().await;

    client(&server)
        .render
        .document(render_input::every_field())
        .await
        .unwrap();

    let received = server.received_requests().await.unwrap();
    assert_eq!(received[0].headers["idempotency-key"], "invoice-INV-001");
}

#[tokio::test]
async fn stored_documents_walks_the_document_lifecycle() {
    let server = api().await;

    stored_documents::store_and_reuse(&client(&server))
        .await
        .unwrap();

    assert_eq!(
        requests(&server).await,
        [
            "POST /v1/render",
            "GET /v1/documents/doc_abc123",
            "GET /pdf",
            "POST /v1/documents/doc_abc123/thumbnails",
            "DELETE /v1/documents/doc_abc123",
        ]
    );
}

#[tokio::test]
async fn document_integrity_reads_the_proof_and_verifies_the_file() {
    let _scratch = scratch().await;
    let server = api().await;
    std::fs::write("invoice.pdf", PDF).unwrap();

    document_integrity::check_integrity(&client(&server))
        .await
        .unwrap();

    assert_eq!(
        requests(&server).await,
        [
            "GET /v1/documents/doc_abc123/proof",
            "POST /v1/integrity/verify"
        ]
    );
}

/// The arms of the snippet swallow their error; anything else is returned.
#[tokio::test]
async fn error_handling_returns_only_the_errors_it_has_no_arm_for() {
    for (status, code, returned) in [
        (400, "VALIDATION_ERROR", false),
        (401, "INVALID_API_KEY", false),
        (404, "TEMPLATE_NOT_FOUND", false),
        (429, "QUOTA_EXCEEDED", false),
        (500, "INTERNAL_ERROR", true),
    ] {
        let server = MockServer::start().await;
        let body = ResponseTemplate::new(status).set_body_json(json!({ "error": code }));
        mount(&server, "POST", "/v1/render", body).await;

        let result = error_handling::render_or_report(&client(&server), input()).await;

        assert_eq!(result.is_err(), returned, "{status} {code}");
    }
}

#[tokio::test]
async fn error_codes_takes_an_api_error() {
    let server = MockServer::start().await;

    // Nothing is mounted: the answer is a 404.
    let error: Error = client(&server).render.pdf(input()).await.unwrap_err();

    error_codes::handle(&error);
}

#[tokio::test]
async fn cancellation_renders_within_its_deadline() {
    let server = api().await;

    cancellation::render_with_deadline(&client(&server), input())
        .await
        .unwrap();

    assert_eq!(requests(&server).await, RENDER_AND_DOWNLOAD);
}

/// A process takes one global subscriber: the README's `tracing` example is run
/// by `tests/docs_tracing.rs`.
#[test]
fn tracing_example_subscribes_to_the_sdk_at_debug() {
    observability_tracing::init_tracing();

    assert!(::tracing::enabled!(target: "poli_page", ::tracing::Level::DEBUG));
    assert!(!::tracing::enabled!(target: "hyper", ::tracing::Level::DEBUG));
}

#[tokio::test]
async fn concurrent_renders_renders_four_invoices() {
    let server = api().await;

    concurrent_renders::render_invoices(&client(&server))
        .await
        .unwrap();

    let sent = requests(&server).await;
    assert_eq!(sent.iter().filter(|r| *r == "POST /v1/render").count(), 4);
}

#[tokio::test]
async fn whoami_examples_ask_who_the_key_is() {
    let server = api().await;
    let client = client(&server);

    tokio_main::print_organization(&client).await.unwrap();
    authentication::print_key_environment(&client)
        .await
        .unwrap();

    assert_eq!(requests(&server).await, ["GET /v1/me", "GET /v1/me"]);
}

#[test]
fn explicit_runtime_drives_a_call() {
    let (runtime, server) = api_sync();

    explicit_runtime::run_on_own_runtime(&client(&server)).unwrap();

    assert_eq!(runtime.block_on(requests(&server)), ["GET /v1/me"]);
}

/// These only build a client, from `POLI_PAGE_API_KEY`: no request is sent.
#[test]
fn client_examples_build_a_client() {
    set_api_key();

    let _ = install::client_from_env().unwrap();
    let _ = new_client::new_client().unwrap();
    let _ = client_options::client_with_options().unwrap();
    let _ = configuration::configured_client().unwrap();
}

#[tokio::test]
async fn timeout_examples_render_and_return_api_errors() {
    let server = api().await;
    let working = client(&server);
    // A dropped server goes back to wiremock's pool: keep it for the whole test.
    let refusing = failing_api(400, "VALIDATION_ERROR").await;
    let refused = client(&refusing);

    cancel_with_timeout::render_with_timeout(&working, input())
        .await
        .unwrap();
    cancellation_program::render_within_ten_seconds(&working)
        .await
        .unwrap();

    assert_eq!(
        requests(&server).await,
        [RENDER_AND_DOWNLOAD, RENDER_AND_DOWNLOAD].concat()
    );
    assert!(cancel_with_timeout::render_with_timeout(&refused, input())
        .await
        .is_err());
    assert!(cancellation_program::render_within_ten_seconds(&refused)
        .await
        .is_err());
}

#[tokio::test]
async fn timeout_examples_give_up_at_their_deadline() {
    let slow = slow_api().await;
    let client = client(&slow);
    // The clock jumps to the next deadline: the example's, before the SDK's 60 s.
    tokio::time::pause();

    cancel_with_timeout::render_with_timeout(&client, input())
        .await
        .unwrap();
    cancellation_program::render_within_ten_seconds(&client)
        .await
        .unwrap();
}

#[tokio::test]
async fn select_example_renders_until_it_is_cancelled() {
    let server = api().await;
    let cancel = Arc::new(Notify::new());

    cancel_with_select::render_unless_cancelled(&client(&server), input(), Arc::clone(&cancel))
        .await
        .unwrap();
    assert_eq!(requests(&server).await, RENDER_AND_DOWNLOAD);

    // The answer comes too late: only the notification can end the call in time.
    let slow = slow_api().await;
    cancel.notify_one();
    let slow = client(&slow);
    let cancelled = cancel_with_select::render_unless_cancelled(&slow, input(), cancel);

    tokio::time::timeout(Duration::from_secs(10), cancelled)
        .await
        .expect("still waiting for the render")
        .unwrap();
}

/// The arms of the snippet swallow every error.
#[tokio::test]
async fn errors_enum_example_handles_every_answer() {
    for (status, code) in [
        (401, "INVALID_API_KEY"),
        (429, "QUOTA_EXCEEDED"),
        (500, "INTERNAL_ERROR"),
    ] {
        let server = failing_api(status, code).await;

        errors_enum::render_and_report(&client(&server)).await;

        assert_eq!(requests(&server).await, ["POST /v1/render"], "{status}");
    }

    let server = api().await;
    errors_enum::render_and_report(&client(&server)).await;
    assert_eq!(requests(&server).await, RENDER_AND_DOWNLOAD);
}

#[tokio::test]
async fn rate_limit_example_returns_only_other_errors() {
    for (status, code, returned) in [
        (429, "QUOTA_EXCEEDED", false),
        (500, "INTERNAL_ERROR", true),
    ] {
        let server = failing_api(status, code).await;

        let result = errors_rate_limit::render_or_back_off(&client(&server)).await;

        assert_eq!(result.is_err(), returned, "{status}");
    }

    let server = api().await;
    errors_rate_limit::render_or_back_off(&client(&server))
        .await
        .unwrap();
}

/// How often each client tries a render that is always refused.
#[tokio::test]
async fn retry_examples_try_as_often_as_they_say() {
    set_api_key();
    let server = failing_api(503, "PUBLISH_IN_PROGRESS").await;
    let hooked = observability_hooks::builder_with_hooks()
        .base_url(server.uri())
        .build()
        .unwrap();
    let single = retries_disabled::builder_without_retries()
        .base_url(server.uri())
        .build()
        .unwrap();

    assert!(hooked.render.pdf(input()).await.is_err());
    assert_eq!(requests(&server).await.len(), 3, "hooks");

    assert!(single.render.pdf(input()).await.is_err());
    assert_eq!(requests(&server).await.len(), 3 + 1, "max_retries(0)");

    assert!(observability_program::render_observed(builder(&server))
        .await
        .is_err());
    assert_eq!(
        requests(&server).await.len(),
        4 + 3,
        "observability program"
    );

    assert!(retries_program::render_with_retries(builder(&server))
        .await
        .is_err());
    assert_eq!(requests(&server).await.len(), 7 + 5, "max_retries(4)");
}

#[tokio::test]
async fn idempotency_key_example_sends_its_key() {
    let server = api().await;

    client(&server)
        .render
        .pdf(idempotency_key::input_with_own_key())
        .await
        .unwrap();

    let received = server.received_requests().await.unwrap();
    assert_eq!(received[0].headers["idempotency-key"], "invoice-INV-001-v1");
}

#[cfg(feature = "blocking")]
#[test]
fn blocking_examples_write_the_pdf() {
    type Example = fn(&poli_page::blocking::PoliPage) -> Result<(), Box<dyn std::error::Error>>;
    let cases: [(Example, &str); 2] = [
        (blocking_quick_start::render_welcome, "welcome.pdf"),
        (blocking_render::render_invoice, "invoice.pdf"),
    ];
    let _scratch = SCRATCH.blocking_lock();
    enter_scratch_dir();
    let (_runtime, server) = api_sync();
    let client = poli_page::blocking::PoliPage::builder()
        .api_key(API_KEY)
        .base_url(server.uri())
        .build()
        .unwrap();

    for (example, file) in cases {
        forget(file);

        example(&client).unwrap();

        assert_eq!(std::fs::read(file).unwrap(), PDF, "{file}");
    }
}
