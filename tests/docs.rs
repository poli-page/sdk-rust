//! The Rust snippets of the guide pages listed in `PAGES` are files under
//! `examples/`. Each one is compiled here as a module and run against a local
//! mock of the API, and the pages import and show those files.

// A module's `main` only builds the client from the environment and calls the
// function the tests below run against the mock.
#[allow(dead_code)]
#[path = "../examples/docs/migration.rs"]
mod migration;

use std::collections::BTreeSet;
use std::path::Path;

use poli_page::PoliPage;
use regex::Regex;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// The guide pages whose Rust comes from `examples/`. A page that is not listed
/// here is not checked.
const PAGES: [&str; 1] = ["docs/src/content/docs/support/migration.mdx"];

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        // A Windows checkout ends lines with CRLF.
        .replace("\r\n", "\n")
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

/// No fence is allowed at all: these pages have no shell or config snippet.
#[test]
fn pages_hold_no_inline_fence() {
    for page in PAGES {
        for (index, line) in read(page).lines().enumerate() {
            assert!(
                !line.trim_start().starts_with("```"),
                "{page}:{}: inline fence; move Rust to a file under examples/",
                index + 1,
            );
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

// ---------------------------------------------------------------------------
// The examples against a mock of the API
// ---------------------------------------------------------------------------

const API_KEY: &str = "pp_sandbox_00000000000000000000000000000000";
const PDF: &[u8] = b"%PDF-1.4 docs";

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
    Mock::given(method("POST"))
        .and(path("/v1/render"))
        .respond_with(ResponseTemplate::new(200).set_body_json(descriptor))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(PDF))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn migration_example_writes_the_pdf() {
    let server = api().await;
    let client = PoliPage::builder()
        .api_key(API_KEY)
        .base_url(server.uri())
        .max_retries(0)
        .build()
        .unwrap();
    // The example writes a relative path: run it in a scratch directory under
    // `target/`, without a file left by an earlier run.
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs");
    std::fs::create_dir_all(&scratch).unwrap();
    std::env::set_current_dir(scratch).unwrap();
    let _ = std::fs::remove_file("welcome.pdf");

    migration::render_welcome(&client).await.unwrap();

    assert_eq!(std::fs::read("welcome.pdf").unwrap(), PDF);
}
