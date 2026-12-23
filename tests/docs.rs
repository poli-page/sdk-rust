//! The Rust snippets of the guide pages listed in `PAGES` are files under
//! `examples/`. Each one is compiled here as a module and run against a local
//! mock of the API, and the pages import and show those files.

// A module's `main` only builds the client from the environment and calls the
// function the tests below run against the mock.
#[allow(dead_code)]
#[path = "../examples/docs/cancel-with-select.rs"]
mod cancel_with_select;
#[allow(dead_code)]
#[path = "../examples/docs/cancel-with-timeout.rs"]
mod cancel_with_timeout;
#[allow(dead_code)]
#[path = "../examples/docs/cancellation-program.rs"]
mod cancellation_program;
#[allow(dead_code)]
#[path = "../examples/docs/errors-enum.rs"]
mod errors_enum;
#[allow(dead_code)]
#[path = "../examples/docs/errors-rate-limit.rs"]
mod errors_rate_limit;
#[allow(dead_code)]
#[path = "../examples/docs/idempotency-key.rs"]
mod idempotency_key;
#[allow(dead_code)]
#[path = "../examples/docs/install.rs"]
mod install;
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
#[path = "../examples/docs/quick-start.rs"]
mod quick_start;
#[allow(dead_code)]
#[path = "../examples/render-to-file.rs"]
mod render_to_file;
#[allow(dead_code)]
#[path = "../examples/docs/retries-disabled.rs"]
mod retries_disabled;
#[allow(dead_code)]
#[path = "../examples/docs/retries-program.rs"]
mod retries_program;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use poli_page::{PoliPage, PoliPageBuilder, RenderInput};
use regex::Regex;
use serde_json::json;
use tokio::sync::Notify;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// The guide pages whose Rust comes from `examples/`. A page that is not listed
/// here is not checked.
const PAGES: [&str; 6] = [
    "docs/src/content/docs/getting-started/install.mdx",
    "docs/src/content/docs/getting-started/quick-start.mdx",
    "docs/src/content/docs/production/cancellation.mdx",
    "docs/src/content/docs/production/errors.mdx",
    "docs/src/content/docs/production/observability.mdx",
    "docs/src/content/docs/production/retries-and-idempotency.mdx",
];

/// Every line a fence that is not Rust may hold. `X.Y` stands for a version.
const ALLOWED_LINES: [(&str, &str); 8] = [
    ("bash", "cargo add poli-page@X.Y serde_json"),
    ("bash", "cargo add tokio --features macros,rt-multi-thread"),
    ("bash", "export POLI_PAGE_API_KEY=pp_sandbox_x"),
    ("toml", "[dependencies]"),
    ("toml", r#"poli-page = "X.Y""#),
    (
        "toml",
        r#"tokio = { version = "1", features = ["macros", "rt-multi-thread"] }"#,
    ),
    ("toml", r#"serde_json = "1""#),
    (
        "toml",
        r#"poli-page = { version = "X.Y", features = ["blocking"] }"#,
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
    body: String,
}

fn fences(markdown: &str) -> Vec<Fence> {
    let mut lines = markdown.lines().enumerate();
    let mut fences = Vec::new();
    while let Some((index, line)) = lines.next() {
        let Some(info) = line.trim_start().strip_prefix("```") else {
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
            body,
        });
    }
    fences
}

/// The files under `examples/` a page imports and shows.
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

/// What the pages show is compiled here, and no file of `examples/docs/` is
/// left unshown.
#[test]
fn shown_examples_are_the_compiled_ones() {
    let shown: BTreeSet<String> = PAGES.iter().flat_map(|page| embedded(page)).collect();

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

/// Answers a render and the download that follows it.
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
    mount(&server, "POST", "/v1/render", ok(descriptor)).await;
    let pdf = ResponseTemplate::new(200).set_body_bytes(PDF);
    mount(&server, "GET", "/pdf", pdf).await;
    server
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

/// The examples write relative paths. A test that runs one holds this lock, in a
/// scratch directory under `target/`.
static SCRATCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn scratch() -> tokio::sync::MutexGuard<'static, ()> {
    let guard = SCRATCH.lock().await;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs");
    std::fs::create_dir_all(&directory).unwrap();
    std::env::set_current_dir(directory).unwrap();
    guard
}

/// Removes `file`, so that what is read back is what the example wrote.
fn forget(file: &str) {
    let _ = std::fs::remove_file(file);
}

/// Only builds a client, from `POLI_PAGE_API_KEY`: no request is sent.
#[test]
fn install_example_builds_a_client() {
    set_api_key();

    let _ = install::client_from_env().unwrap();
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
    let slow = MockServer::start().await;
    let late = ResponseTemplate::new(500).set_delay(Duration::from_secs(60));
    mount(&slow, "POST", "/v1/render", late).await;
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
    let slow = MockServer::start().await;
    let late = ResponseTemplate::new(500).set_delay(Duration::from_secs(60));
    mount(&slow, "POST", "/v1/render", late).await;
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

#[test]
fn tracing_example_subscribes_to_the_sdk_at_debug() {
    observability_tracing::init_tracing();

    assert!(::tracing::enabled!(target: "poli_page", ::tracing::Level::DEBUG));
    assert!(!::tracing::enabled!(target: "hyper", ::tracing::Level::DEBUG));
}
