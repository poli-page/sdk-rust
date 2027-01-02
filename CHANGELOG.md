# Changelog

All notable changes to `poli-page` (Rust) are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Breaking changes and their upgrade path are summarized in [MIGRATION.md](MIGRATION.md).

## [Unreleased]

### Added

- `ThumbnailOptions::short_side`, a field and a builder method: the short side of each page in pixels, whatever its orientation. `width` is its deprecated name; the API refuses both together. A `ThumbnailOptions` literal that names every field needs the new one, or `..Default::default()`.
- `error_codes::UNSUPPORTED_FEATURE` (422, `Error::BadRequest`, not retried): the document uses something the renderer does not support, named in the message. `render.*` and `documents.thumbnails` can answer it.
- `DocumentDescriptor::diagnostics` (`Option<Vec<Diagnostic>>`): what a render did without failing (a clipped element, a missing asset, a dropped font). An empty list when the API reported nothing; `None` when it sent no such field (`documents.get`, an older API). New type `Diagnostic`, `#[non_exhaustive]`, with `kind`, `message`, `element_id` (sent for `clipped`) and `path` (sent for `missing-asset` and `dropped-font`); `kind` is a plain string, so a kind the API adds comes back unchanged. It serializes back in camelCase, without the absent options.
- A commit of `main` installs under the next release's version, now `0.33.0`: `poli-page = { git = "https://github.com/poli-page/sdk-rust.git", rev = "<commit>", version = "0.33" }`.
- A release that removes a public symbol of the last one without a new major is refused (`scripts/check-contract-version.sh`).
- `DocumentDescriptor::delete_after` (`Option<String>`, ISO 8601) and `DocumentDescriptor::storage` (`String`), on `render.document` and `documents.get`: an ephemeral document is deleted at `delete_after`; `None` for a permanent one. `storage` is an open set (`"ephemeral"`, `"permanent"`, any value the API adds comes back unchanged); both read as empty (`None`, `""`) from an API that does not send them. The SDK never compares `delete_after` with its clock: a deleted document is `410 DOCUMENT_GONE`.
- `client.render.preview(input)` (POST `/v1/preview`) returns the paginated HTML of a template and its page count as a `DocumentPreviewResult`, with the same input, auto idempotency key and errors as `render.document`. Nothing is stored. The blocking client has it too.
- `client.auth.whoami()` (GET `/v1/me`) returns `WhoAmI { auth, key, org }`: how the credential authenticated, the API key (never its secret) and the organization. New types `WhoAmI`, `WhoAmIAuth`, `WhoAmIKey`, `WhoAmIOrg` and `WhoAmIServiceAccount`, all `#[non_exhaustive]`; `mode`, `key_type`, `role` and `tier` are plain strings, so a value the API adds comes back unchanged. The API's `user` field is not exposed. The new `Auth` namespace has a blocking twin, `blocking::Auth`.
- `error_codes::ORGANIZATION_DELETION_SCHEDULED` and `error_codes::ACCOUNT_DELETION_SCHEDULED` (401, `Error::Auth`), `error_codes::ENVIRONMENT_NOT_FOUND` (404, `Error::NotFound`), `error_codes::STORAGE_ERROR` and `error_codes::TEMPLATE_HTML_MISSING` (500, `Error::Api`, retried like any 5xx).
- Constants for the codes the SDK raises itself: `error_codes::INVALID_OPTIONS`, `NETWORK_ERROR`, `TIMEOUT`, `DOWNLOAD_FAILED`, `INVALID_RESPONSE` and `IO_ERROR`. The values `Error::code` returns do not change.

### Changed

- CI, the integration tests and the Release workflow run the API contract
  v0.33.0-dev.3. Since v0.32.0, a diagnostic's kind can also be
  `"ignored-attribute"` or `"ignored-style"`, and `Diagnostic::kind` is a plain
  string. The rest is for the integration libraries and the contract's own
  checks, so the SDK behaves the same.
- CI, the integration tests and the Release workflow run the API contract
  v0.32.0 (contract format 6). The SDK behaves the same. The contract
  test now also checks a request's headers, a descriptor's `diagnostics` and a
  client built without options, and the census every public member of the two
  client types. `Diagnostic::kind` can be `"missing-character"`.
- CI, the integration tests and the Release workflow run the API contract
  v0.31.0. Its only change since v0.29.0: `render.*` and
  `documents.thumbnails` can answer `422 UNSUPPORTED_FEATURE`.
- CI, the integration tests and the Release workflow run the API contract
  v0.29.0. Its only change since v0.29.0-dev.6: `documents.thumbnails` no longer
  answers `429 OVERAGE_CAP_EXCEEDED`, so that case is gone. The SDK behaves the
  same.
- The reference pages of the docs site take their methods, params and codes from
  the contract's census: `render.preview` and `auth.whoami` have a page and an
  example, and the errors page lists every code of the contract. `cargo test`
  now runs the contract's docs check, so it also needs `npm`, `rustup` (it
  installs the extractor's nightly) and git.
- CI, the integration tests and the Release workflow run the API contract
  v0.29.0-dev.6 (contract format 4). Its SDK cases are those of v0.29.0-dev.2,
  so the SDK behaves the same. The contract test now also runs the contract's
  census: `cargo test` fails on a public method, param or error code that is
  missing or extra, and needs `curl`, Python 3.9+ and the network.
- CI, the integration tests and the Release workflow run the API contract
  v0.29.0-dev.2 (contract format 3). Every SDK case that runs in this SDK must
  now pass: `tests/contract-skip.json` is gone, a full run fails unless all of
  those cases passed, and `cargo test` fails, instead of skipping the contract,
  when `POLI_CONTRACT` is not set.
- CI, the integration tests and the Release workflow run the API contract
  v0.26.0-dev.1, whose document descriptor carries `deleteAfter` and `storage`.
- CI, the integration tests and the Release workflow run the API contract
  v0.25.0, which adds the `render.preview` and `auth.whoami` cases (see Added)
  and no error code. The v0.24.0 routes (`POST /v1/preview` is now
  `render.preview`; `POST /v1/projects/:project/uploads` is not exposed) and its
  publish error codes (`PROJECT_TOO_LARGE`, `UPLOAD_NOT_FOUND`,
  `UPLOAD_CHECKSUM_MISMATCH`, `UPLOAD_FILE_MISSING`) belong to project
  publishing, which this SDK does not expose.

### Fixed

- The docs and comments say that `sandbox` documents expire at most 7 days after
  creation, not 30 days.
- Reference docs: each method page lists the error codes the API contract gives its
  route, plus those the SDK raises itself.

## [0.19.0] - 2026-12-05

### Added

- `DocumentDescriptor::sha256` (`Option<String>`): the SHA-256 of the stored PDF. `None` from an API older than 0.19, or when no hash was recorded.
- `client.documents.proof(id)` (GET `/v1/documents/:id/proof`) returns `DocumentProofResult { proof, jws }`: the recorded hashes and the same payload signed by Poli Page. The SDK does not verify the signature. New types `DocumentProofResult`, `DocumentProof`, `DocumentProofDocument` and `DocumentProofHashes`; `state`, `type` and `version` are not validated, so a value the API adds comes back unchanged.
- `client.documents.verify(sha256)` (POST `/v1/integrity/verify`) returns `VerifyResult { matches }`, the documents whose PDF has this hash. `client.documents.verify_bytes(&bytes)` and `client.documents.verify_file(path)` hash locally with SHA-256, then call `verify`; the PDF is never uploaded, and `verify_file` reads a regular file in chunks. New types `VerifyResult` and `IntegrityMatch`. The blocking client has the same four methods.
- `Error::Read` (`io_error`, `Failed to read file: <path>: <reason>`): `verify_file` could not read the path, which is missing, not a regular file (a directory, a FIFO, a device) or unreadable. No status, never retried, no request sent.
- `error_codes::PROOF_NOT_AVAILABLE` (404, `Error::NotFound`: no hash was recorded for the document) and `error_codes::PROOF_SIGNING_UNAVAILABLE` (503, retried like any 5xx).
- `sha2` is now a normal dependency, for the local hash.
- The six integrity types are `#[non_exhaustive]`, so a field the API adds to the proof can come in a minor release: read their fields, do not build them or match them exhaustively.

### Changed

- CI, the integration tests and the Release workflow run the API contract
  v0.19.0.

## [0.18.0] - 2026-12-04

### Added

- `error_codes::PROJECT_ROLE_REQUIRED` (403, `Error::PermissionDenied`: your role on this restricted project is too low, the body names `requiredRole`) and `error_codes::PROJECT_ACCESS_REQUIRES_PRO` (403, `Error::PermissionDenied`: project-level access needs the Pro plan or above). Neither is retried.

### Changed

- CI, the integration tests and the Release workflow run the API contract
  v0.18.0.

## [0.17.0] - 2026-12-01

Conformance with the Poli Page API contract v0.17.0
([poli-page/api-contract](https://github.com/poli-page/api-contract)). The
crate goes from 0.15 to 0.17, sharing its major.minor with the API (see
[RELEASING.md](RELEASING.md#versions)). No breaking change: upgrading needs
only the requirement `poli-page = "0.17"`.

### Added

- `error_codes::API_KEY_EXPIRED` (401, `Error::Auth`) and `error_codes::PROJECT_OUT_OF_SCOPE` (403, `Error::PermissionDenied`), the two codes API v0.17.0 adds for expired and project-restricted keys. Neither is retried.

### Changed

- The API contract is pinned to v0.17.0 in the CI, integration and release workflows.

### Security

- `Cargo.lock` moves `url` to 2.5.9 (and `form_urlencoded` to 1.2.3), which fixes RUSTSEC-2026-0592 (stack overflow in `Url::origin()` on nested `blob:` URLs).

## [0.15.0] - 2026-11-17

Conformance with the Poli Page API contract v0.15.0
([poli-page/api-contract](https://github.com/poli-page/api-contract)). The
crate shares its major.minor with the Poli Page API (see
[RELEASING.md](RELEASING.md#versions)), so it goes from 0.13 to 0.15. No API
change: upgrading needs only the requirement `poli-page = "0.15"`.

### Changed

- CI, the integration tests and the Release workflow run the API contract
  v0.15.0 (format 2): the harness fails a call that returns sooner than the
  case's `expect.minCallMs`, timed on a monotonic clock, which the
  `timeout.hang` and `download.timeout` cases now use instead of a
  per-request `minGapMsBefore`. The contract adds the retry rule
  R-WAIT-FULL: no wait (a timeout or a retry delay) ends early. Tokio's
  timers round their deadline up to the next millisecond and never fire
  early, so the SDK already met it unchanged.
- The `User-Agent` carries `poli-page-sdk-rust/0.15.0`.

## [0.13.1] - 2026-11-05

Licensed under MIT only; 0.13.0 and earlier stay available under MIT OR Apache-2.0.

### Changed

- The crate is now licensed under MIT only (it was `MIT OR Apache-2.0`). Versions already published on crates.io stay available under `MIT OR Apache-2.0`.

## [0.13.0] - 2026-11-02

Conformance with the Poli Page API contract v0.13.0
([poli-page/api-contract](https://github.com/poli-page/api-contract)). The
crate now shares its major.minor with the Poli Page API (see
[RELEASING.md](RELEASING.md#versions)), so it goes from 0.11 to 0.13. See
[MIGRATION.md](MIGRATION.md#from-0110-to-0130).

### Added

- `Error::InvalidResponse` (`invalid_response`): a 2xx answer whose body is
  not JSON, from a method that expects JSON (`render.*`, `documents.get`,
  `documents.thumbnails`). Its message is
  `Invalid response: HTTP <status> body is not JSON`, its `status()` the real
  2xx, its `request_id()` the answer's `X-Request-Id`, its `source()` the JSON
  error. It is never retried: something between the SDK and the API (a proxy,
  a captive portal) answered, and would answer the same way again.
  `to_payload()` gives it status 502, since an integration must not answer an
  error with a 2xx.
- `Error::Io` (`io_error`): `render_to_file` (async and blocking) could not
  write the file. Its message is `Failed to write PDF: <path>: <reason>`: the
  path the caller gave (never the temporary file), then the
  `std::io::Error`'s own text. It has no status, is never retried, and the
  `std::io::Error` is its `source()`.
- The presigned-URL download is bounded by the client's `timeout` (the
  input's `timeout` when set, for `render.pdf` and `render.pdf_stream`):
  - `render.pdf` and `DocumentDescriptor::download_pdf()`: the whole
    download, body included;
  - `render.pdf_stream` (and so `render_to_file`): an idle timeout, the wait
    for the first byte and each gap between two chunks, so a large PDF read
    at the caller's pace is not cut off.

  Past it, the call fails with `DOWNLOAD_FAILED`, the message
  `Failed to download PDF: timeout` and no status, never retried. A timeout
  of an injected `reqwest::Client` that fires during the download gives the
  same error. The download had no bound before, so a storage that stopped
  answering could hold a call for ever.
- `RELEASING.md` and `scripts/check-contract-version.sh`: the Release
  workflow and `scripts/release.sh` refuse a tag whose major.minor differs
  from the pinned API contract's.

### Changed

- **BREAKING**: a 2xx answer whose body is not JSON was `Error::Internal`
  (`INTERNAL_ERROR`); it is now `Error::InvalidResponse`
  (`invalid_response`). A JSON body of an unexpected shape is still
  `INTERNAL_ERROR`.
- **BREAKING**: `render_to_file` reports a file it cannot write (creating a
  parent directory, creating, writing or renaming the file) as `Error::Io`
  (`io_error`, `Failed to write PDF: <path>: <reason>`); it was
  `Error::InvalidOptions` with a message of its own.
- **BREAKING**: `render_to_file` writes to a temporary file next to the
  target (`.<name>.<random>.part`) and renames it over the target once the
  PDF is complete. A failed call (a render error, a broken, short or
  timed-out download, a write error, a dropped future) now leaves an
  existing file as it was and creates no file; it used to truncate the
  target and could leave a partial PDF. A symbolic link at the target is
  resolved first: the file it points to is replaced and the link stays a
  link. An existing file keeps its permission mode, but its owner and hard
  links do not survive the rename, which makes a new file. An existing path
  that is not a regular file (a directory, a FIFO, a device, a socket) is
  refused with `Failed to write PDF: <path>: not a regular file`, and a file
  this process may not write (read-only) with `io_error` too; both are left
  as they are. These checks read the file's metadata only (`access(W_OK)` on
  Unix, the read-only attribute on Windows) and, with the temporary file,
  come before the render, so a path that cannot be written costs no render.
- `render.pdf` and `download_pdf()` fail with `DOWNLOAD_FAILED` when the
  download takes longer than `timeout` in all (60 s by default). Use
  `render.pdf_stream` or `render_to_file` for a PDF that takes longer to
  download, or raise `timeout`.
- `on_error` now fires when a 2xx body cannot be decoded (`invalid_response`
  or `INTERNAL_ERROR`); it fired only for errors of the request itself.
- `to_payload()` is documented and tested as the exact body an integration
  answers with: the keys `code`, `message`, `status` and `requestId`, and
  nothing else (unchanged).
- The install snippets ask for `0.13`.

## [0.11.0] - 2026-10-30

Conformance with the Poli Page API contract v1.3.0
([poli-page/api-contract](https://github.com/poli-page/api-contract)). See
[MIGRATION.md](MIGRATION.md#from-0100-to-0110).

### Changed

- **BREAKING**: `QUOTA_EXCEEDED` and `OVERAGE_CAP_EXCEEDED` (429) and
  `STORAGE_ACCESS_DENIED` (502) are no longer retried, even with a
  `Retry-After` header, and `Error::is_retryable()` now returns `false` for
  them (it returned `true` for any 429 or 5xx). They last until the monthly
  reset or until the bucket access is restored, so the SDK used to wait up to
  30 s per retry for nothing. `RATE_LIMIT_EXCEEDED` and every other 429 and
  5xx are still retried. The retry loop and `is_retryable()` now share one rule.
- **BREAKING**: `DOWNLOAD_FAILED` (`Error::Download`) is never retryable:
  `is_retryable()` returns `false` whatever the storage status, 429 and 5xx
  included (it returned `true` for a storage 5xx or 429). The SDK never
  retried the download; the predicate now says so.
- **BREAKING**: the predicates read the status, as the SDK specification
  says: `is_auth_error()` is status 401 or 403, `is_rate_limit_error()` 429,
  `is_validation_error()` 400 only. A `DOWNLOAD_FAILED` refused by the storage
  with 403 is now an auth error, and an `Error::Api` with status 429 or 400
  now answers `true` to the matching predicate. An `Error::BadRequest` with
  status 422 is no longer a validation error (`is_validation_error()` was
  `true` for any `BadRequest`).
- **BREAKING**: SDK error messages are the exact texts of the SDK
  specification, and the `Display` of the SDK-side variants is that text:
  - `invalid_options` for a missing or empty API key: `apiKey is required`
    (was `api_key is required`, displayed `invalid options: api_key is required`).
  - `network_error`: `Network request failed` (was the reqwest error text,
    displayed `network error: …`); the reqwest error is still the `source()`.
  - `timeout`: `Request timed out after <ms>ms`, the attempt's timeout in
    whole milliseconds (was `request timed out after 60s`); `to_payload()`
    said `request timed out`.
  - `aborted`: `Request was aborted` (was `request was aborted`).
  - `DOWNLOAD_FAILED`: `Failed to download PDF: HTTP <status>` (was
    `Failed to download PDF: <status> <reason>`, displayed
    `download failed: …`), and `Failed to download PDF: network error` when
    the storage does not answer or the body breaks off (was the reqwest error
    text, now the `source()`). A body that breaks off has no status any more.
  - A non-JSON error body: `HTTP <status>` (was
    `HTTP <status>: response body was not valid JSON`); the code is still
    `INTERNAL_ERROR` with the real status.
- **BREAKING**: the API-status variants (`BadRequest`, `Auth`,
  `PermissionDenied`, `NotFound`, `Gone`, `RateLimited`, `Api`) have a new
  `source: Option<Box<dyn std::error::Error + Send + Sync>>` field: the error
  that broke the answer's body while it was read. Code that builds these
  variants adds `source: None`; a pattern without `..` adds the field.
- **BREAKING**: `Retry-After` is read as integer seconds (digits only) or an
  HTTP-date. Any other value (`-1`, `1.5`, `soon`) falls back to the backoff;
  `-1` used to retry at once. An integer too large for `i64` clamps to the
  30 s cap (it fell back to the backoff). `Retry-After-Ms` is ignored, as
  before.
- The per-attempt `timeout` now bounds the whole attempt: the connection, the
  request, the answer and its whole body, with an injected `reqwest::Client`
  too. The body was read outside the timeout, so a slow-dripping answer could
  outlive it.
- A 2xx answer cut off mid-body is `network_error`, and one that outlasts the
  timeout is `timeout`: both are retried like any network failure (a retried
  render can then store a second document, as with any retry after the
  request reached the API). `on_response` fires once the body is read.
- A non-2xx answer whose body breaks off or outlasts the timeout while it is
  read is a malformed error body: `INTERNAL_ERROR`, `HTTP <status>`, the real
  status and request id, the read error as `source()`, retried by its status
  (a 503 is retried, a 400 is not). It was `network_error`, always retried.
- An error body whose `code`, `error`, `detail`, `title` or `message` is not a
  string ignores that field instead of being read as a non-JSON body; JSON
  that is not an object gives `unknown_error` and `HTTP <status>`.
- `to_payload()` uses `Error::message()` for its `message`; `status` and
  `requestId` serialize as `null` when unknown, as before.
- A retry wait is never shorter than its delay: if the timer wakes early, the
  SDK sleeps again for the rest.
- **BREAKING**: `PageFormat`, `Orientation` and `ThumbnailFormat` keep a value
  the SDK does not know: their catch-all is `Unknown(String)`, holding the
  wire value verbatim, and it serializes back unchanged (it was a
  payload-less `Unknown` that dropped the value, spec §10). The enums are no
  longer `Copy` (they are `Clone`, `Eq` and `Hash`); they gain `as_str()`,
  `Display` and `From<&str>` / `From<String>`, which map the known wire values
  to their variant.
- A retry with no delay (`Retry-After: 0`) still yields to the runtime once
  before the next attempt.
- The minimum `reqwest` is 0.12.28.

### Added

- `Error::message()`: the bare explanation (spec §8.1 `message`), without the
  prefix `Display` adds to API errors.
- Known error code `TEMPLATE_UNSAFE` (400: the template, a partial or an SVG
  asset holds an injection attempt; `detail` names it; not retried) in
  `error_codes` and the docs.
- `tests/contract.rs` runs every SDK case of the API contract against a local
  mock server, one test per case id; CI pins the contract by commit
  (`poli-page/api-contract` action) and Dependabot proposes each new version.
  Run it locally with
  `POLI_CONTRACT=<path to contract.json> cargo test --all-features --test contract`.

### Fixed

- A request is never resent behind the SDK's back. reqwest's default retry
  policy resent a request the server refused over HTTP/2 (`REFUSED_STREAM`, a
  graceful `GOAWAY`) on its own: `on_request` did not see that send,
  `max_retries` did not count it. Those were sends of a request the server
  said it never processed (RFC 9113 §8.7), so no render was stored twice,
  but they were sends the SDK neither counted nor reported. The SDK's own client
  turns that policy off, so the failure surfaces as `network_error` and goes
  through the SDK's retry. HTTP/2 is not one of the SDK's reqwest features,
  but Cargo turns it on when the application's own reqwest has it. A client
  injected with `http_client(...)` keeps its own policy: build it with
  `.retry(reqwest::retry::never())`. Over HTTP/1.1, hyper sends a request
  again only when none of it reached the reused connection, which is not a
  resend; a request lost after it was written comes back as `network_error`.
- Docs: the retries page and the README no longer claim the API deduplicates
  on `Idempotency-Key`. It does not: the key is stable across the retries of
  one call, and a render retried after a late 5xx, a `timeout` or a
  `network_error` can store a second document.

## [0.10.0] - 2026-10-27

Implements the Poli Page environments contract. Breaking, with no
deprecation window: the API has dropped template versions, the
authenticated preview and inline-HTML rendering.

### Removed

- **BREAKING**: `render.preview` (async and `blocking`), `PreviewResult` and the
  `/v1/render/preview` path. `documents.preview(id)`
  (`GET /v1/documents/:id/preview`) stays.
- **BREAKING**: `InlineModeInput` and the old `RenderInput` enum with its `From` impls.
- **BREAKING**: The `version` input field and `DocumentDescriptor::version`. A render
  uses the project's copy published in the API key's environment.
- **BREAKING**: The `Environment` enum.
- **BREAKING**: Error codes `VERSION_NOT_FOUND`, `INVALID_VERSION_FORMAT`,
  `VERSION_REQUIRED`, `INVALID_VERSION_FOR_KEY_ENV`,
  `MISSING_PROJECT_OR_TEMPLATE`, `GONE` (the API answers `410 DOCUMENT_GONE`)
  and `PAYMENT_REQUIRED` (payment grace is `403 ORGANIZATION_PAYMENT_GRACE`).

### Changed

- **BREAKING**: `ProjectModeInput` is renamed `RenderInput` and is the only render input
  type. The `POST /v1/render` body holds only `project`, `template`, `data`,
  `metadata`, `format`, `orientation` and `locale`; unset optional fields
  are omitted.
- **BREAKING**: `DocumentDescriptor::environment` is a `String`: any environment name the
  API returns (e.g. `staging`) is passed through unchanged.
- **BREAKING**: `documents.thumbnails(id, options)` takes `Option<ThumbnailOptions>`
  (async and `blocking`). Every option is optional: `ThumbnailOptions::width`
  is `Option<u32>`, `ThumbnailOptions` derives `Default`,
  `ThumbnailOptions::new()` takes no argument and `.width(n)` sets the
  width. With no option set the body is `{}` and the API defaults apply
  (width 400, JPEG; 0.9.0 documented PNG). The SDK does not check bounds;
  the API answers `400 VALIDATION_ERROR`.
- `documents.delete` is documented as idempotent: it resolves on `204`,
  including for an already-deleted document.
- Doc examples use `pp_sandbox_...` keys; a key is `pp_{env}_{32 hex}`.
- The integration test renders `getting-started`/`welcome` with no version
  (`POLI_PAGE_TEST_VERSION` is gone).
- README and docs site: the quick start renders `getting-started`/`welcome`
  with a sandbox key and no version; "Authentication & environments" has
  the key format and regex, the environment table, the sandbox properties
  (watermarked, not counted, 30-day expiry) and the `poli-watermark` note;
  the preview / inline-HTML sections are replaced by a link to the
  playground (https://play.poli.page); the errors pages list the current
  API codes; the install snippets use `poli-page = "0.10"`.
- Demo (`cargo run --example demo`): asks for a sandbox key at
  `https://app.poli.page/orgs/{YOUR_ORG}/keys`, checks a pasted key against
  the key-format regex only, renders `getting-started`/`welcome` with
  `{ "name": "SDK Demo" }`, and ends with the `not-found` step (template
  `does-not-exist`, `404 TEMPLATE_NOT_FOUND`), which prints the error's
  code, status, message and request id; any other error, or a success,
  fails the demo. An empty `POLI_PAGE_BASE_URL` counts as unset.
- Integration workflow: an unset `POLI_PAGE_TEST_BASE_URL` secret (which
  GitHub Actions passes as an empty string) is dropped, so the SDK's
  default base URL applies.

### Added

- **BREAKING**: `ThumbnailFormat::Webp`. `ThumbnailFormat` is not
  `#[non_exhaustive]`, so an exhaustive `match` on it needs a `Webp` arm.
- Known error codes `PUBLISH_IN_PROGRESS` (503, retried like any 5xx,
  honouring `Retry-After`), `ENVIRONMENT_MISMATCH`,
  `PROJECT_NOT_IN_ENVIRONMENT`, `TEMPLATE_NOT_FOUND`, `DOCUMENT_GONE`,
  `ENVIRONMENT_PROTECTED`, `ORGANIZATION_PAYMENT_GRACE`, `EMPTY_DOCUMENT`,
  `STORAGE_ACCESS_DENIED`, `ORGANIZATION_MIGRATING`, `PROJECT_NOT_FOUND`,
  `TEMPLATE_ERROR`, `THUMBNAILS_NOT_AVAILABLE`, `RATE_LIMIT_EXCEEDED`,
  `RENDER_BODY_TOO_LARGE`, `DOCUMENT_TOO_LARGE`, `RENDER_TIMEOUT` (31 API
  codes in all). Unknown codes still pass through verbatim.

## [0.9.0] - 2026-06-18

First published release of the Rust SDK on crates.io. Behaviour parity with
`@poli-page/sdk@1.0.0` (Node) is the explicit goal. Shipped pre-1.0 (`0.x`) so
the public API can settle against real downstream use before committing to a
stable `1.0.0`; until then, breaking changes may land in `0.(x+1).0` minor
bumps (per Cargo's 0.x semver rules).

### Added

- `PoliPageBuilder::http_client(reqwest::Client)` (and the same on
  `blocking::PoliPageBuilder`) — inject a pre-built `reqwest::Client` to
  share a connection pool with the rest of your application or layer
  custom TLS / proxies / middleware at the `reqwest` level. The SDK's
  own `timeout` still applies; consumers must depend on a compatible
  `reqwest` 0.12.x.
- Nightly integration CI: `.github/workflows/integration.yml` runs the
  `--features integration --ignored` suite against the live API on a
  06:00 UTC cron + push-to-main, scoped to the upstream repo so
  fork PRs don't require the `POLI_PAGE_API_KEY` secret. Resolves the
  prior doc/CI mismatch with `CONTRIBUTING.md`.

- **Async-first client** `PoliPage` with `render` and `documents`
  sub-namespaces reachable as public fields. Cheap to clone — internally an
  `Arc<ClientInner>`.
- **`render` namespace**:
  - `render.pdf(input) -> bytes::Bytes` — two-hop: POST `/v1/render` then
    GET the descriptor's `presigned_pdf_url`.
  - `render.pdf_stream(input) -> impl Stream<Item = Result<Bytes, Error>>`
    — same two hops, streaming second hop chunk-by-chunk.
  - `render.preview(input)` — accepts both project-mode and inline-mode
    input via `impl Into<RenderInput>`. Returns `PreviewResult { html,
    total_pages, environment }`.
  - `render.document(input) -> DocumentDescriptor` — POST `/v1/render`
    only, no auto-download. Descriptor carries a back-reference to the
    parent client so `download_pdf()` works fluently.
- **`documents` namespace**:
  - `documents.get(id) -> DocumentDescriptor`
  - `documents.preview(id) -> DocumentPreviewResult { html, page_count }`
    — assembled from a `text/html` response body plus the
    `X-Document-Page-Count` header (NaN-tolerant: defaults to `0`).
  - `documents.thumbnails(id, opts) -> Vec<Thumbnail>` — body wrapped as
    `{ thumbnails: opts }`, response unwrapped from `{ thumbnails: [...] }`.
  - `documents.delete(id) -> ()`
  - All four URL-encode the `:id` path segment (JS `encodeURIComponent`
    parity, including `/` → `%2F`).
- **Native sum type for compile-time mode enforcement**:
  `pub enum RenderInput { Project(ProjectModeInput), Inline(InlineModeInput) }`
  with `From` impls for both. `render.pdf(InlineModeInput { … })` is a
  compile error — inline mode flows only through `render.preview`.
- **`DocumentDescriptor::download_pdf()`** — fluent helper that fetches
  PDF bytes from the descriptor's `presigned_pdf_url`. The S3 second-hop
  is unauthenticated and not subject to the SDK's retry policy.
- **`poli_page::render_to_file(client, input, path)`** — async free
  function that creates parent dirs and streams chunks to disk in
  bounded memory.
- **Optional `blocking` Cargo feature** — `blocking::PoliPage` plus
  parallel `blocking::Render` / `blocking::Documents` / `blocking::render_to_file`.
  Each method wraps the async equivalent in `runtime.block_on(...)`
  against a single current-thread tokio runtime owned by the client.
  `blocking::Render::pdf_stream` returns a `std::io::Read` adapter
  (`BlockingPdfReader`).
- **Single `Error` enum** with `thiserror` derive — 13 variants split
  into reserved (`InvalidOptions`, `Connection`, `Timeout`, `Aborted`,
  `Download`, `Internal`) and per-API-status (`BadRequest`, `Auth`,
  `PermissionDenied`, `NotFound`, `Gone`, `RateLimited`, `Api`).
  `Error` derives `Clone` (the boxed `source` is dropped on clone — see
  `RetryEvent`).
- **Predicate helpers** on `Error`: `is_auth_error` (401 + 403),
  `is_rate_limit_error`, `is_validation_error`, `is_network_error`,
  `is_retryable`. Accessors: `status()`, `code()`, `request_id()`.
- **`poli_page::error_codes` module** — the full §7.4 set of API code
  constants (`MISSING_API_KEY`, `INVALID_API_KEY`, `PAYMENT_REQUIRED`,
  `FORBIDDEN`, `ORGANIZATION_CANCELLED`, `ORGANIZATION_PURGED`,
  `NOT_FOUND`, `VERSION_NOT_FOUND`, `DOCUMENT_NOT_FOUND`, `GONE`,
  `VALIDATION_ERROR`, `MISSING_DATA`, `MISSING_PROJECT_OR_TEMPLATE`,
  `MISSING_TEMPLATE_SLUG`, `PROJECT_REQUIRED_FOR_DOCUMENT`,
  `INVALID_VERSION_FORMAT`, `VERSION_REQUIRED`,
  `INVALID_VERSION_FOR_KEY_ENV`, `QUOTA_EXCEEDED`,
  `OVERAGE_CAP_EXCEEDED`, `INTERNAL_ERROR`).
- **Auto-generated `Idempotency-Key`** (UUID v4) on every POST; per-call
  override via `ProjectModeInput::idempotency_key`.
- **Retry policy** — 5xx, 429, network, timeout retried up to
  `max_retries` (default 2). Exponential backoff with jitter in
  `[0.5, 1.5)`; honours `Retry-After` (cap 30 s); past dates clamp to
  `Duration::ZERO`; unparseable values fall back to computed backoff.
  The second-hop presigned fetch is never retried.
- **Observability hooks** — `on_retry(|&RetryEvent|)` and
  `on_error(|&Error|)` registered via the builder. Wrapped in
  `catch_unwind` so a panicking hook never breaks the request.
- **`tracing` integration** — `polipage.request` span per attempt with
  `method`, `url`, `attempt`, and `request_id` (recorded once the
  response arrives, on success or error).
- **Per-attempt timeout** via `tokio::time::timeout`; drop-based
  cancellation works natively.
- **TLS backend choice**: pure-Rust `rustls` by default;
  opt into `native-tls` for system OpenSSL.
- **`docs.rs` feature badge** on the `blocking` module via
  `#[cfg_attr(docsrs, doc(cfg(feature = "blocking")))]`.
- **MSRV `1.93`** — `current stable - 2 minors` per §12.6. Enforced in CI
  with `cargo +1.93 build --locked --all-features`.
- **`#![forbid(unsafe_code)]`** at the crate root.
- **Doctests on every public method** — `cargo test --doc` is a CI gate.
- **Dual-licensed MIT OR Apache-2.0** — Rust-ecosystem convention.

### Changed

- `#[must_use]` added to the `PoliPage`, `Render`, and `Documents` client
  handle types (both async and `blocking` flavours), to `PoliPage::builder`,
  `ThumbnailOptions::new`, and to every `Error` accessor / predicate
  (`is_auth_error`, `is_rate_limit_error`, `is_validation_error`,
  `is_network_error`, `is_retryable`, `status`, `code`, `request_id`).
  Compile-time nudge only; no behaviour change.
- Lints tightened: `#![warn(clippy::pedantic, clippy::cargo)]` enabled at
  the crate root with a curated allow-list (`module_name_repetitions`,
  `missing_errors_doc`, `multiple_crate_versions`, the cast group,
  `duration_suboptimal_units`, `doc_markdown`). Caught a handful of
  cleanups in `render.rs`, `documents.rs`, and `tests/`.
- `examples/demo.rs` now writes output PDFs and HTML to `examples/outputs/`
  (git-ignored, excluded from the published crate) instead of the OS temp
  directory — easier to inspect across runs.
- `examples/demo.rs` step 7 (`documents.thumbnails`) tolerates Free-tier keys:
  on `403 THUMBNAILS_NOT_AVAILABLE` it prints a skip notice and continues to
  steps 8–9 instead of aborting the round-trip. Mirrors the Node SDK
  integration test pattern at `tests/integration/documents.integration.test.ts`.

### Notes

- This is the **first release of the Rust SDK**. There is no prior
  `0.x` line to migrate from. The Node SDK's
  [CHANGELOG](https://github.com/poli-page/sdk-node/blob/main/CHANGELOG.md)
  documents the underlying API contract evolution.
- Behaviour parity is verified by porting Node's `tests/internal/http.test.ts`
  (~30 unit tests) and the `renderPreview` / `renderPdf` / `renderDocument`
  / `renderPdfStream` / `documents.*` describe blocks (40+ wiremock tests).
- The `examples/demo.rs` produces a PDF byte-equivalent to the Node
  demo's `render.pdf` output when run against the same template.
