# Poli Page SDK for Rust

[![Crates.io](https://img.shields.io/crates/v/poli-page?style=flat&logo=rust&logoColor=ffffff&label=Crates.io)](https://crates.io/crates/poli-page)
[![Downloads](https://img.shields.io/crates/d/poli-page?style=flat&logo=rust&logoColor=ffffff&label=Downloads)](https://crates.io/crates/poli-page)
[![Ci](https://img.shields.io/github/actions/workflow/status/poli-page/sdk-rust/ci.yml?branch=main&style=flat&logo=githubactions&logoColor=ffffff&label=Ci)](https://github.com/poli-page/sdk-rust/actions/workflows/ci.yml)
[![Codeql](https://img.shields.io/github/actions/workflow/status/poli-page/sdk-rust/codeql.yml?branch=main&style=flat&logo=github&logoColor=ffffff&label=Codeql)](https://github.com/poli-page/sdk-rust/actions/workflows/codeql.yml)
[![Coverage](https://img.shields.io/codecov/c/github/poli-page/sdk-rust?style=flat&logo=codecov&logoColor=ffffff&label=Coverage)](https://codecov.io/gh/poli-page/sdk-rust)
[![Msrv](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fpoli-page%2Fsdk-rust%2Fmain%2FCargo.toml&query=%24.package.rust-version&prefix=v&style=flat&logo=rust&logoColor=ffffff&label=Msrv)](https://www.rust-lang.org/)
[![Lint](https://img.shields.io/badge/Lint-clippy-blue?style=flat&logo=rust&logoColor=ffffff)](https://github.com/rust-lang/rust-clippy)
[![Deps](https://img.shields.io/badge/Deps-up%20to%20date-brightgreen?style=flat&logo=rust&logoColor=ffffff)](https://deps.rs/repo/github/poli-page/sdk-rust)
[![Docs](https://img.shields.io/badge/Docs-online-brightgreen?style=flat&logo=readthedocs&logoColor=ffffff)](https://poli-page.github.io/sdk-rust/)
[![License](https://img.shields.io/github/license/poli-page/sdk-rust?style=flat&logo=gnu&logoColor=ffffff&label=License)](LICENSE)

Official Rust SDK for [Poli Page](https://poli.page) — render polished PDFs from HTML templates via the Poli Page API.

→ **Documentation**: **<https://poli-page.github.io/sdk-rust/>**
→ API reference on docs.rs: <https://docs.rs/poli-page>

## Install

```toml
[dependencies]
poli-page  = "0.19"
serde_json = "1"
tokio      = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Or via `cargo add`:

```bash
cargo add poli-page@0.19 serde_json
cargo add tokio --features macros,rt-multi-thread
```

`poli-page@0.19` and a `"0.19"` requirement never pick a prerelease. No
prerelease has been published yet. Once one is on crates.io (a version such
as `X.Y.Z-rc.1`, see [CONTRIBUTING.md](CONTRIBUTING.md#stable-vs-prerelease)),
pin it exactly: `cargo add poli-page@X.Y.Z-rc.1`.

To use work that is not released yet, depend on a commit of `main`, which
carries the next release's version:
`poli-page = { git = "https://github.com/poli-page/sdk-rust.git", rev = "<commit>", version = "0.33" }`.

Requires Rust 1.93 or later. See [MSRV policy](#msrv) below.

## Quick start

The SDK ships both an async client (default) and an optional blocking wrapper. Pick the one that matches your call site.

### Async

#### Render the welcome template

<!-- example: examples/docs/quick-start.rs -->
```rust
use poli_page::{PoliPage, RenderInput};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_welcome(&client).await
}

pub async fn render_welcome(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let pdf = client
        .render
        .pdf(RenderInput {
            project: "getting-started".into(),
            template: "welcome".into(),
            data: json!({ "name": "SDK Demo" }),
            ..Default::default()
        })
        .await?;
    // pdf is `bytes::Bytes`
    std::fs::write("welcome.pdf", &pdf)?;
    Ok(())
}
```

Run it with a sandbox key: `POLI_PAGE_API_KEY=pp_sandbox_x cargo run` (replace `pp_sandbox_x` with your key). Every organization gets a `getting-started` project with a `welcome` template, published into its `sandbox` environment when the organization is created, so the snippet runs as-is on a fresh organization. `getting-started` is a normal, editable project: if your organization renamed it, deleted it or removed it from `sandbox`, the API answers `404 PROJECT_NOT_FOUND` or `404 PROJECT_NOT_IN_ENVIRONMENT`. Use a fresh organization in that case.

A render uses the project's copy published in the API key's environment; there is no version to pick. For your own templates, publish the project to that environment, then swap the slugs.

To try a template or raw HTML without an API key, use the playground at [play.poli.page](https://play.poli.page).

#### Write a PDF to disk

<!-- example: examples/docs/quick-start-to-file.rs -->
```rust
use poli_page::{PoliPage, RenderInput};
use serde_json::json;

pub async fn save_welcome(client: &PoliPage) -> Result<(), poli_page::Error> {
    poli_page::render_to_file(
        client,
        RenderInput {
            project: "getting-started".into(),
            template: "welcome".into(),
            data: json!({ "name": "SDK Demo" }),
            ..Default::default()
        },
        "./welcome.pdf",
    )
    .await
}
```

`render_to_file` streams response bytes directly to disk (bounded memory). It creates parent directories if missing and writes to a temporary file next to the target (`.<name>.<random>.part`), renamed over the target once the PDF is complete: a failed call leaves an existing file as it was and creates no file. A symbolic link at the target is resolved first, so the file it points to is replaced and the link stays a link. An existing file keeps its permission mode; its owner and hard links do not survive the rename, which makes a new file. A target that is not a regular file (a directory, a FIFO, a device) or is read-only is refused with `io_error` before the render and left as it is. When the file cannot be written, the error is `io_error` (`Failed to write PDF: <path>: <reason>`, naming the path you gave, the `std::io::Error` as `source()`).

#### Stream — for large PDFs or piping to S3 / HTTP responses

<!-- example: examples/render-pdf-stream.rs -->
```rust
//! Demonstrates: client.render.pdf_stream(input) — bounded-memory streaming.
use futures_core::Stream;
use poli_page::{PoliPage, RenderInput};
use serde_json::json;
use std::future::poll_fn;
use std::pin::Pin;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    let total = stream_invoice(&client).await?;
    println!("Streamed {total} bytes");
    Ok(())
}

/// Returns the number of bytes streamed.
pub async fn stream_invoice(client: &PoliPage) -> Result<usize, poli_page::Error> {
    let stream = client
        .render
        .pdf_stream(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001", "total": 1280 }),
            ..Default::default()
        })
        .await?;

    // `stream` implements `futures_core::Stream<Item = Result<bytes::Bytes, Error>>`.
    // Pipe it into an HTTP response, an S3 upload, or any other sink.
    let mut stream = std::pin::pin!(stream);
    let mut total = 0usize;
    while let Some(chunk) = poll_fn(|cx| Pin::new(&mut stream).poll_next(cx)).await {
        let chunk = chunk?;
        total += chunk.len();
    }
    Ok(total)
}
```

The example imports `futures_core`: add it with `cargo add futures-core`. To call `stream.next().await` (`StreamExt`) instead of `poll_fn`, run `cargo add futures-util`; the `futures_core`, `poll_fn` and `Pin` imports are then not needed.

The client's `timeout` bounds the download as an idle timeout: the wait for the first byte and each gap between two chunks, not the total, so a large PDF read at your own pace is not cut off. `render.pdf` and `download_pdf()` bound the whole download instead. Past it, the error is `DOWNLOAD_FAILED` with `Failed to download PDF: timeout`.

#### Try it locally — runnable demo

```bash
cargo run --example demo
```

The demo exercises every public method end-to-end against the API. It reads `POLI_PAGE_API_KEY` and the optional `POLI_PAGE_BASE_URL` from the environment, and the key from `./.env`. With no key, it asks for a sandbox key (`pp_sandbox_…`), checks its format and saves it to `.env`, so later runs are silent. It renders `getting-started`/`welcome` and writes its output to `examples/outputs/` (git-ignored), in nine steps:

1. `render.pdf`
2. `render.pdf_stream`
3. `render_to_file`
4. `render.document`
5. `documents.get`
6. `documents.thumbnails` (the demo carries on if the organization's plan does not include thumbnails: the API answers `403 THUMBNAILS_NOT_AVAILABLE`)
7. `documents.preview`
8. `documents.delete`
9. `not-found`: renders template `does-not-exist` with empty data. The API answers `404 TEMPLATE_NOT_FOUND`, and the demo prints the error's code, status, message and request id. Any other error, or a success, fails the demo.

### Blocking

For sync callers (short scripts, CLI tools, callers from a non-async host), opt into the `blocking` feature:

```toml
[dependencies]
poli-page = { version = "0.19", features = ["blocking"] }
```

<!-- example: examples/docs/blocking-quick-start.rs -->
```rust
use poli_page::{blocking::PoliPage, RenderInput};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PoliPage::new(std::env::var("POLI_PAGE_API_KEY")?)?;
    render_welcome(&client)
}

pub fn render_welcome(client: &PoliPage) -> Result<(), Box<dyn std::error::Error>> {
    let pdf = client.render.pdf(RenderInput {
        project: "getting-started".into(),
        template: "welcome".into(),
        data: json!({ "name": "SDK Demo" }),
        ..Default::default()
    })?;
    std::fs::write("welcome.pdf", &pdf)?;
    Ok(())
}
```

The blocking client owns a single-threaded tokio runtime and forwards each method through `runtime.block_on(...)` — same code path as the async surface, no protocol differences.

## Working with stored documents

Every render produces a stored document, accessible via `document_id` for later download or thumbnails. `render.pdf` and `render.pdf_stream` are conveniences that chain a presigned-URL fetch internally to return bytes; `render.document` returns just the descriptor (skip the auto-download when you'll fetch the bytes later).

<!-- example: examples/docs/stored-documents.rs -->
```rust
use poli_page::{PoliPage, RenderInput, RenderMetadata, ThumbnailOptions};
use serde_json::json;

pub async fn store_and_reuse(client: &PoliPage) -> Result<(), poli_page::Error> {
    // 1. Render and store
    let mut metadata = RenderMetadata::new();
    metadata.insert("customerId".into(), "cust_123".into());
    let doc = client
        .render
        .document(RenderInput {
            project: "billing".into(),
            template: "invoice".into(),
            data: json!({ "invoiceNumber": "INV-001" }),
            metadata: Some(metadata),
            ..Default::default()
        })
        .await?;
    // doc.document_id, doc.environment, doc.page_count, doc.size_bytes, doc.presigned_pdf_url, doc.metadata, …

    // 2. Later, fetch a fresh presigned URL + download
    let fresh = client.documents.get(&doc.document_id).await?;
    let pdf = fresh.download_pdf().await?;

    // 3. Generate thumbnails (`None` uses the API defaults: short side 400, JPEG)
    let thumbs = client
        .documents
        .thumbnails(
            &doc.document_id,
            Some(ThumbnailOptions::new().short_side(320)),
        )
        .await?;

    // 4. When done, soft-delete (deleting it again also succeeds)
    client.documents.delete(&doc.document_id).await?;

    println!("{} bytes, {} thumbnail(s)", pdf.len(), thumbs.len());
    Ok(())
}
```

The presigned URL has a 15-minute TTL. If `download_pdf()` fails with `Error::Download { status: Some(403), .. }`, call `documents.get(id)` to refresh and retry. A document rendered in `sandbox` expires at most 7 days after creation.

### Document integrity

Every document records the SHA-256 of its PDF. `DocumentDescriptor::sha256` carries it (`None` from an API older than 0.19, or when no hash was recorded). Two methods turn it into a proof, and two helpers check a PDF you hold:

<!-- example: examples/docs/document-integrity.rs -->
```rust
use poli_page::PoliPage;

pub async fn check_integrity(client: &PoliPage) -> Result<(), poli_page::Error> {
    // The proof of a document's generation: the recorded hashes, and the same
    // payload signed by Poli Page as a compact JWS.
    let result = client.documents.proof("doc_abc123").await?;
    println!(
        "{} {}",
        result.proof.hashes.pdf_sha256, result.proof.document.state
    );

    // Does this PDF come from Poli Page? The hash is computed here: the file is
    // never uploaded.
    let found = client.documents.verify_file("invoice.pdf").await?;
    for m in &found.matches {
        println!("{} ({})", m.document_id, m.state);
    }
    Ok(())
}
```

- `documents.proof(id)` returns `DocumentProofResult { proof, jws }`. It also answers for a deleted or expired document (`proof.document.state` is `available`, `deleted` or `expired`). A document with no recorded hash gets `404 PROOF_NOT_AVAILABLE`.
- The SDK does not verify the signature and makes no JWKS call. To check `jws` offline, fetch `/.well-known/jwks.json` and verify the ES256 signature with a JOSE library.
- `documents.verify(sha256)` returns `VerifyResult { matches }`, the documents of your key's scope whose PDF has this hash, newest first. No match is an empty list. The value is sent as given: a hash that is not 64 lowercase hex characters gets `400 VALIDATION_ERROR`.
- `documents.verify_bytes(&bytes)` hashes the bytes it is given, then calls `verify`. `documents.verify_file(path)` reads the regular file in chunks, never whole into memory, hashes it, then calls `verify`. Neither uploads the PDF.
- `verify_file` refuses anything that is not a regular file (a directory, a FIFO, a device) before opening it, and a path that cannot be read, with `Error::Read` (`io_error`, `Failed to read file: <path>: <reason>`, the `std::io::Error` as `source()`). No request is sent then. To hash a stream, collect it and use `verify_bytes`.
- `state` (on a proof and on a match), `proof.type` and `proof.version` are open sets: a value the API adds comes back unchanged. A proof field this SDK does not know is dropped; the `jws` still holds it.

## Authentication & environments

An API key belongs to one environment of your organization, and its text names that environment: `pp_{env}_` followed by 32 lowercase hex characters. Environment names are 1-20 characters: lowercase letters, digits and single inner hyphens, starting with a letter. A full key matches:

```text
^pp_(?=[a-z][a-z0-9-]{0,19}_)[a-z][a-z0-9]*(?:-[a-z0-9]+)*_[0-9a-f]{32}$
```

| Environment                           | Key            | Watermark | Counted |
| ------------------------------------- | -------------- | --------- | ------- |
| `sandbox` (every org)                 | `pp_sandbox_…` | yes       | no      |
| `live` (every org, deletable on Pro+) | `pp_live_…`    | no        | yes     |
| created on Pro+ (e.g. `staging`)      | `pp_staging_…` | no        | yes     |

"Counted" means the render counts toward the organization's monthly PDF quota. `sandbox` documents are watermarked, are not counted and expire at most 7 days after creation. There is no watermark option: a template that wants a watermark outside `sandbox` uses the `poli-watermark` class.

Standard and service keys share this one format. A render uses the project's copy published in the key's environment, and `DocumentDescriptor::environment` reports the environment a document was rendered in. Every key uses the same endpoint, `https://api.poli.page`. The SDK sends the key as a Bearer token. It does not check the key's format or environment: only an empty key is rejected, with `Error::InvalidOptions`, when the client is built.

## Methods

| Method | Returns | Description |
|---|---|---|
| `client.render.pdf(input)` | `Result<Bytes, Error>` | Render a PDF, return bytes |
| `client.render.pdf_stream(input)` | `Result<impl Stream<Item = Result<Bytes, Error>>, Error>` | Render and stream the response |
| `client.render.document(input)` | `Result<DocumentDescriptor, Error>` | Render and return descriptor (skip auto-download) |
| `client.render.preview(input)` | `Result<DocumentPreviewResult, Error>` | Paginated HTML preview of a template (`POST /v1/preview`); nothing is stored |
| `client.auth.whoami()` | `Result<WhoAmI, Error>` | The identity of your key: how it authenticated, the key (never its secret) and the organization |
| `client.documents.get(id)` | `Result<DocumentDescriptor, Error>` | Retrieve a stored document |
| `client.documents.preview(id)` | `Result<DocumentPreviewResult, Error>` | Stored document's paginated HTML |
| `client.documents.thumbnails(id, options)` | `Result<Vec<Thumbnail>, Error>` | Page thumbnails (JPEG/WebP/PNG, base64); `options` is `Option<ThumbnailOptions>` |
| `client.documents.delete(id)` | `Result<(), Error>` | Soft-delete a stored document (a re-delete also succeeds) |
| `client.documents.proof(id)` | `Result<DocumentProofResult, Error>` | The proof of a document's generation, and its signed JWS |
| `client.documents.verify(sha256)` | `Result<VerifyResult, Error>` | The documents whose PDF has this SHA-256 |
| `client.documents.verify_bytes(bytes)` | `Result<VerifyResult, Error>` | Hash the bytes here, then `verify` |
| `client.documents.verify_file(path)` | `Result<VerifyResult, Error>` | Hash a file here (read in chunks), then `verify` |
| `poli_page::render_to_file(client, input, path)` | `Result<(), Error>` | Render and stream to disk |
| `DocumentDescriptor::download_pdf()` | `Result<Bytes, Error>` | Fetch PDF bytes from the descriptor's presigned URL |

All methods are mirrored on `blocking::PoliPage` / `blocking::Render` / `blocking::Documents` under the `blocking` feature (sync signatures — no `.await`).

## Configuration

Use the builder for non-default options:

<!-- example: examples/docs/client-options.rs -->
```rust
use poli_page::PoliPage;
use std::time::Duration;

pub fn client_with_options() -> Result<PoliPage, poli_page::Error> {
    PoliPage::builder()
        .api_key(std::env::var("POLI_PAGE_API_KEY").unwrap())
        .max_retries(3)
        .retry_delay(Duration::from_millis(500))
        .timeout(Duration::from_secs(60))
        .build()
}
```

| Option | Type | Default | Description |
|---|---|---|---|
| `api_key` | `String` | (required) | API key; it names its environment (`pp_{env}_…`) |
| `base_url` | `String` | `https://api.poli.page` | API base URL |
| `max_retries` | `u32` | `2` | Max retry attempts on retryable errors |
| `retry_delay` | `Duration` | 500 ms | Base delay before the first retry |
| `timeout` | `Duration` | 60 s | Per-attempt timeout, body included; also bounds the PDF download |
| `on_retry` | `Fn(&RetryEvent) + Send + Sync` | — | Called before each retry sleep |
| `on_error` | `Fn(&Error) + Send + Sync` | — | Called once per terminal failure |

## Error handling

The SDK returns a single `Error` enum for every failure (API errors, network failures, timeouts, download failures, invalid responses, file write failures, builder validation):

<!-- example: examples/docs/error-handling.rs -->
```rust
use poli_page::{Error, PoliPage, RenderInput};

pub async fn render_or_report(client: &PoliPage, input: RenderInput) -> Result<(), Error> {
    match client.render.pdf(input).await {
        Ok(pdf) => println!("{} bytes", pdf.len()),
        Err(err) if err.is_auth_error() => { /* refresh credentials */ }
        Err(err) if err.is_rate_limit_error() => { /* queue for later */ }
        Err(err) if err.is_validation_error() => eprintln!("bad input: {err}"),
        Err(err) if err.is_network_error() => eprintln!("network/timeout: {err}"),
        Err(Error::NotFound { code, .. }) => eprintln!("not found: {code}"),
        Err(err) => return Err(err),
    }
    Ok(())
}
```

Every API-error variant exposes `status()` (HTTP status), `code()` (the wire error code) and `request_id()` (the `X-Request-Id` header, invaluable for support). `message()` is the bare explanation: for SDK-side errors the exact text every Poli Page SDK uses (`apiKey is required`, `Network request failed`, `Request timed out after <ms>ms`, `Failed to download PDF: HTTP <status>`, `Failed to download PDF: timeout`, `Invalid response: HTTP <status> body is not JSON`, `Failed to write PDF: <path>: <reason>`, `Failed to read file: <path>: <reason>`, …), which is also their `Display`. `to_payload()` returns all four, with the bare message, as one `ErrorPayload` with exactly the keys `code`, `message`, `status` and `requestId` (`status` and `requestId` are `null` when unknown; `status` is 503 for `network_error`, 504 for `timeout` and 502 for `invalid_response`).

Two SDK codes come from outside the API: `invalid_response` is a 2xx answer whose body is not JSON where the method expects JSON (something between you and the API answered, such as a proxy or a captive portal); it keeps the real 2xx in `status()` and the `request_id()`. `io_error` is a file `render_to_file` could not write (`Error::Io`) or `documents.verify_file` could not read (`Error::Read`, `Failed to read file: <path>: <reason>`). Neither is retried. The predicates read the status: `is_auth_error()` is 401 or 403, `is_rate_limit_error()` 429, `is_validation_error()` 400.

Four authentication and permission codes tell you what to do next, and none is retried. `API_KEY_EXPIRED` (401, `Error::Auth`): the key's expiry has passed, so create a new key in the dashboard and update `POLI_PAGE_API_KEY`. `PROJECT_OUT_OF_SCOPE` (403, `Error::PermissionDenied`): the key is restricted to other projects than the one rendered, so use a key that includes the project (not to be confused with the playground's `400 PROJECT_NOT_ALLOWED`). `PROJECT_ROLE_REQUIRED` (403, `Error::PermissionDenied`): your role on this restricted project is too low (the body names `requiredRole`), so ask a maintainer of the project, or an owner or admin, for it. `PROJECT_ACCESS_REQUIRES_PRO` (403, `Error::PermissionDenied`): project-level access needs the Pro plan or above. `INVALID_API_KEY` also covers a revoked key, a deleted environment, and a disabled or deleted service account. A document outside a restricted key's projects answers `404 DOCUMENT_NOT_FOUND`.

For not-found, lifecycle and billing failures, match the wire code directly:

<!-- example: examples/docs/error-codes.rs -->
```rust
use poli_page::{error_codes, Error};

pub fn handle(err: &Error) {
    match err.code() {
        error_codes::PROJECT_NOT_FOUND | error_codes::PROJECT_NOT_IN_ENVIRONMENT => {
            /* the project is not published in this key's environment */
        }
        error_codes::TEMPLATE_NOT_FOUND => { /* show 404 */ }
        error_codes::ORGANIZATION_PAYMENT_GRACE => { /* "Billing is past due." */ }
        error_codes::ORGANIZATION_CANCELLED => { /* "Subscription cancelled." */ }
        error_codes::DOCUMENT_GONE => { /* the document was deleted */ }
        _ => { /* fall through to predicate-based handling above */ }
    }
}
```

Unknown codes from a newer API pass through verbatim in `code()`.

## Cancellation

Rust async cancellation is **drop-based**: dropping the future cancels the in-flight request. Combine with `tokio::time::timeout` for an external deadline:

<!-- example: examples/docs/cancellation.rs -->
```rust
use poli_page::{PoliPage, RenderInput};
use std::time::Duration;

pub async fn render_with_deadline(
    client: &PoliPage,
    input: RenderInput,
) -> Result<(), Box<dyn std::error::Error>> {
    // The outer `?` is for `Elapsed`, the inner one for the SDK `Error`.
    let pdf = tokio::time::timeout(Duration::from_secs(10), client.render.pdf(input)).await??;
    println!("{} bytes", pdf.len());
    Ok(())
}
```

Per-attempt timeout is set via the builder's `timeout(Duration)`. Mid-retry sleeps are also cancellable for free — dropping the future stops the `tokio::time::sleep`.

## Observability

The SDK emits structured `tracing` spans and events out of the box. Add a subscriber to your binary:

<!-- example: examples/docs/tracing.rs -->
```rust
pub fn init_tracing() {
    tracing_subscriber::fmt::init();
}
```

Each HTTP attempt creates a `polipage.request` span with `method`, `url`, `attempt`, and `request_id` (recorded once the response arrives, on success or error). The `request_id` field appears on both happy-path and error spans — log correlation works on the 99% case, not just on failures.

Two SDK-level hooks complement tracing:

- **`on_retry(|&RetryEvent|)`** — fires before each retry sleep with the attempt number, sleep duration, and triggering error.
- **`on_error(|&Error|)`** — fires once per terminal failure (retries exhausted, non-retryable error).

Hooks are wrapped in `catch_unwind` — a panicking callback never breaks the request.

## Retries & idempotency

The SDK retries on **5xx** (including `503 PUBLISH_IN_PROGRESS` while a publish holds the project), **429**, **network errors**, and **timeouts**, except `QUOTA_EXCEEDED`, `OVERAGE_CAP_EXCEEDED` (429) and `STORAGE_ACCESS_DENIED` (502), which waiting cannot fix: those are returned at once. Before retry `n` (1-based) the SDK waits `retry_delay × 2^(n−1) × j`, with `j` a random factor in `[0.5, 1.5)`; a `Retry-After` header (integer seconds or HTTP-date, clamped to 30 s) replaces it when the server sends one. `Retry-After-Ms` is ignored. 4xx errors other than 429 are never retried.

Every request the server receives is one of the SDK's attempts: the SDK's own `reqwest` client never resends a request by itself (reqwest's retry policy, which resends refused HTTP/2 requests, is off). If you inject a client with `http_client(...)`, build it with `.retry(reqwest::retry::never())` too.

Every POST sends an auto-generated `Idempotency-Key` (UUID v4), the same on every retry of that call. The API does not deduplicate on it, so a render retried after a late 5xx, a `timeout` or a `network_error` can store a second document. Override the key per call via `RenderInput::idempotency_key`.

The second-hop presigned-URL fetch (for `render.pdf` / `render.pdf_stream` / `DocumentDescriptor::download_pdf`) is **single-attempt** and **unauthenticated** — it carries its own signature and doesn't participate in the SDK's retry policy: its `DOWNLOAD_FAILED` is never retryable, whatever the storage status, a timeout included. `invalid_response` and `io_error` are never retried either.

## Type system

`RenderInput` is a struct and the only input of `render.pdf`, `render.pdf_stream`, `render.document`, `render.preview` and `render_to_file`:

<!-- example: examples/docs/render-input.rs -->
```rust
use poli_page::{Orientation, PageFormat, RenderInput, RenderMetadata};
use serde_json::json;
use std::time::Duration;

/// Every field of `RenderInput`.
pub fn every_field() -> RenderInput {
    let mut metadata = RenderMetadata::new();
    metadata.insert("customerId".into(), "cust_123".into());
    RenderInput {
        project: "billing".into(),
        template: "invoice".into(),
        data: json!({ "invoiceNumber": "INV-001" }),
        format: Some(PageFormat::A4),
        orientation: Some(Orientation::Landscape),
        locale: Some("fr-FR".into()),
        metadata: Some(metadata),
        idempotency_key: Some("invoice-INV-001".into()), // the Idempotency-Key header
        timeout: Some(Duration::from_secs(90)),          // per-call timeout, not sent
    }
}
```

`project`, `template` and `data` are required by the API; the optional fields are left out of the request when `None`. `RenderInput::default()` sets `data` to JSON `null`, so always set it: `json!({})` is sent as `{}`.

Wire fields that are `string | null` in the API map to `Option<String>` in Rust. `DocumentDescriptor::environment` is a plain `String`: any environment name the API returns. Forward-compatible enums (`PageFormat`, `Orientation`, `ThumbnailFormat`) carry an `Unknown(String)` variant that keeps a value the SDK does not know verbatim and serializes it back unchanged, so a server-side addition passes through old SDK versions. `From<&str>` builds one from its wire value, and `as_str()` gives it back.

## Concurrency & thread-safety

The client is `Send + Sync + Clone`. Share it across tasks by cloning — clones share the underlying connection pool — or wrap it in `Arc` if you prefer. Concurrent calls to `render` are independent; there is no per-request mutable state on the client itself.

## Runtime support

- **Server-side only.** API keys are secrets, whatever their environment, and must never ship to a browser. Call the SDK from your backend and proxy results to the client.
- **Async-first** on the tokio runtime (default).
- **Sync wrapper** via the `blocking` Cargo feature.
- **TLS backend** defaults to `rustls` (pure Rust). Switch to system OpenSSL with `features = ["native-tls"]` if your environment needs it.

## MSRV

Current MSRV: **Rust 1.93**.

We track *current stable minus 2 minor releases* — the same cadence `tokio`, `reqwest`, and `serde` document. With Rust on a 6-week release cycle, that's a ~3-month window. MSRV bumps are MINOR releases with a clear note in [MIGRATION.md](MIGRATION.md).

## Documentation & support

- Platform docs: [docs.poli.page](https://docs.poli.page)
- crate rustdoc: [docs.rs/poli-page](https://docs.rs/poli-page)
- Sign up & generate API keys: [app.poli.page](https://app.poli.page)
- Issues: [github.com/poli-page/sdk-rust/issues](https://github.com/poli-page/sdk-rust/issues)

## License

[MIT](LICENSE) © Poli Page
