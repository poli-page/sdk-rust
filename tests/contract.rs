//! Conformance with the Poli Page API contract
//! (<https://github.com/poli-page/api-contract>).
//!
//! CI downloads the `contract.json` of the commit `api-contract.pin` names and
//! sets `POLI_CONTRACT` to its path. Every `kind: "sdk"` case runs as its own
//! test, named by the case id, against a local HTTP/1.1 server on
//! `127.0.0.1:0` that answers the case's `responses` in order (`drop` closes
//! the connection, `hang` never answers) and records each request. The test
//! then compares the recorded requests, the `on_request` / `on_retry` events
//! and the normalized result with the case's `expect`. Timing is checked as
//! lower bounds in integer milliseconds: gaps between requests are measured on
//! the server, a call's own duration (`minCallMs`) on the test's monotonic clock.
//!
//! With the `blocking` feature, each case runs a second time through
//! `blocking::PoliPage`, as `<case id>::blocking`. Cancellation cases run on
//! neither client and are listed as ignored. A blocking call cannot be
//! abandoned, so a `stopAfterRetryEvents` case runs to its end there and is
//! compared whole.
//!
//! No case is allowed to fail or to be left out: a full run also fails unless
//! the ids that passed are all the contract's `sdk` ids, on each client, minus
//! those whose `requires` the client does not have (see `not_run_reason`).
//!
//! The mirror's census (`tests/contract/census.rs`) runs beside the cases, as
//! `api_census::surface_matches_the_contract`: no public method, param or error
//! code of this SDK is missing from the contract's, and none is extra. It needs
//! the network, `curl` and Python 3.9+ with `venv`.
//!
//! So does the docs check (`tests/contract/docs.rs`), run as
//! `api_docs::the_reference_covers_the_contract`: the reference pages generated
//! from the census leave no method or code undocumented. It needs `npm`,
//! `rustup` and git too.
//!
//! Locally: `POLI_CONTRACT=/path/to/contract.json cargo test --test contract`.
//! A missing `POLI_CONTRACT` is an error.

use std::collections::{BTreeMap, BTreeSet, HashMap};
#[cfg(feature = "blocking")]
use std::io::Read as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use libtest_mimic::{Arguments, Failed, Trial};
#[cfg(feature = "blocking")]
use poli_page::blocking;
use poli_page::{
    DocumentDescriptor, DocumentProofResult, Error, Orientation, PageFormat, PoliPage, RenderInput,
    RenderMetadata, Thumbnail, ThumbnailFormat, ThumbnailOptions, VerifyResult, WhoAmI,
};
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

#[path = "contract/census.rs"]
mod census;
#[path = "contract/docs.rs"]
mod docs;
#[path = "contract/mirror.rs"]
mod mirror;

// ---------------------------------------------------------------------------
// Contract format 6 (README of poli-page/api-contract)
// ---------------------------------------------------------------------------

const KNOWN_FORMAT_VERSION: u64 = 6;

/// This SDK's name in `policy.cancellationSdks`.
const SDK_NAME: &str = "rust";

/// The client's key when a case sets no `apiKey`.
const TEST_API_KEY: &str = "pp_sandbox_00000000000000000000000000000000";

/// Only turns a stuck case into a failure. A blocking `stopAfterRetryEvents`
/// case runs to its end, so it can sit out a capped `Retry-After` (30 s);
/// raise this if a case has two such waits.
const CASE_TIMEOUT: Duration = Duration::from_secs(60);

/// The normalization ids this file applies; each must be listed in the
/// contract's policy.
const NORMALIZATIONS_USED: [&str; 11] = [
    "N-STATUS-NULL",
    "N-REQID-NULL",
    "N-BYTES",
    "N-DELETE-NULL",
    "N-THUMBS-ARRAY",
    "N-PREVIEW",
    "N-IDENTITY",
    "N-DESCRIPTOR",
    "N-PROOF",
    "N-VERIFY",
    "N-DURATION-MS",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contract {
    policy: Policy,
    cases: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Policy {
    cancellation_sdks: Vec<String>,
    /// The ids of what a test may normalize before comparing.
    normalizations: Vec<String>,
    /// The keys of the body an integration answers an error with:
    /// `Error::to_payload()`.
    impl_error_body: Option<Vec<String>>,
    /// The status `to_payload()` answers for the SDK codes that have none of
    /// their own (or a 2xx).
    impl_status_for_sdk_code: Option<BTreeMap<String, u16>>,
    /// The SDK codes and their exact messages.
    sdk_errors: Option<BTreeMap<String, SdkErrorPolicy>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SdkErrorPolicy {
    message: String,
    /// The message of the file helper's read failure (`io_error` only).
    read_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SdkCase {
    api_key: Option<String>,
    /// Absent: the client is built without them, so its defaults apply.
    options: Option<ClientOptions>,
    call: SdkCall,
    responses: Vec<Value>,
    expect: Expect,
    stop_after_retry_events: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClientOptions {
    max_retries: u32,
    retry_delay_ms: u64,
    timeout_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SdkCall {
    method: String,
    args: Vec<Value>,
    cancel_after_ms: Option<u64>,
}

#[derive(Deserialize)]
struct Expect {
    requests: Vec<Value>,
    events: Vec<Value>,
    result: Value,
    /// Lower bound on the whole call's duration (formatVersion 2).
    #[serde(rename = "minCallMs")]
    min_call_ms: Option<u64>,
}

fn load_contract(path: &str) -> Result<Contract, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let raw: Value = serde_json::from_str(&text).map_err(|e| format!("{path} is not JSON: {e}"))?;
    let version = raw
        .get("formatVersion")
        .ok_or_else(|| format!("{path} is not a contract.json: it has no formatVersion"))?;
    if version.as_u64() != Some(KNOWN_FORMAT_VERSION) {
        return Err(format!(
            "contract.json formatVersion {version} is not supported (this test reads format \
             {KNOWN_FORMAT_VERSION}): update tests/contract.rs"
        ));
    }
    serde_json::from_value(raw).map_err(|e| format!("{path}: unexpected contract shape: {e}"))
}

// ---------------------------------------------------------------------------
// Placeholders: {{mock}}, {{httpDate+N}}
// ---------------------------------------------------------------------------

fn placeholder_regex() -> Regex {
    Regex::new(r"\{\{([^}]*)\}\}").expect("placeholder regex")
}

fn substitute_str(text: &str, mock: &str) -> Result<String, String> {
    let date = Regex::new(r"^httpDate\+(\d+)$").expect("httpDate regex");
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for caps in placeholder_regex().captures_iter(text) {
        let whole = caps.get(0).expect("match");
        out.push_str(&text[last..whole.start()]);
        let name = &caps[1];
        if name == "mock" {
            out.push_str(mock);
        } else if let Some(d) = date.captures(name) {
            let seconds: u64 = d[1].parse().map_err(|e| format!("{{{{{name}}}}}: {e}"))?;
            // An HTTP-date has whole seconds: round to the nearest one.
            let at = SystemTime::now() + Duration::from_secs(seconds);
            let millis = at
                .duration_since(UNIX_EPOCH)
                .expect("after epoch")
                .as_millis();
            let seconds = u64::try_from((millis + 500) / 1000).expect("seconds fit in u64");
            let rounded = UNIX_EPOCH + Duration::from_secs(seconds);
            out.push_str(&httpdate::fmt_http_date(rounded));
        } else {
            return Err(format!("unknown contract placeholder {{{{{name}}}}}"));
        }
        last = whole.end();
    }
    out.push_str(&text[last..]);
    Ok(out)
}

fn substitute(value: &Value, mock: &str) -> Result<Value, String> {
    Ok(match value {
        Value::String(s) => Value::String(substitute_str(s, mock)?),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| substitute(item, mock))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| Ok((k.clone(), substitute(v, mock)?)))
                .collect::<Result<_, String>>()?,
        ),
        other => other.clone(),
    })
}

// ---------------------------------------------------------------------------
// Mock server
// ---------------------------------------------------------------------------

enum Body {
    Empty,
    Json(Value),
    Text(String),
    Bytes(Vec<u8>),
}

enum Step {
    Answer {
        status: u16,
        headers: Vec<(String, String)>,
        body: Body,
    },
    Drop,
    Hang,
}

fn parse_step(raw: &Value) -> Result<Step, String> {
    let obj = raw
        .as_object()
        .ok_or_else(|| format!("response step is not an object: {raw}"))?;
    if let Some(fault) = obj.get("fault") {
        return match fault.as_str() {
            Some("drop") => Ok(Step::Drop),
            Some("hang") => Ok(Step::Hang),
            _ => Err(format!("unknown fault {fault}")),
        };
    }
    let status = obj
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|s| u16::try_from(s).ok())
        .ok_or_else(|| format!("response step has no status: {raw}"))?;
    let mut headers = Vec::new();
    if let Some(h) = obj.get("headers") {
        let h = h.as_object().ok_or("response headers must be an object")?;
        for (name, value) in h {
            let value = value
                .as_str()
                .ok_or_else(|| format!("header {name} must be a string"))?;
            headers.push((name.clone(), value.to_owned()));
        }
    }
    let bodies = ["json", "text", "base64"]
        .iter()
        .filter(|k| obj.contains_key(**k))
        .count();
    if bodies > 1 {
        return Err(format!("response step has more than one body: {raw}"));
    }
    let body = if let Some(v) = obj.get("json") {
        Body::Json(v.clone())
    } else if let Some(v) = obj.get("text") {
        Body::Text(v.as_str().ok_or("text must be a string")?.to_owned())
    } else if let Some(v) = obj.get("base64") {
        Body::Bytes(decode_base64(v.as_str().ok_or("base64 must be a string")?)?)
    } else {
        Body::Empty
    };
    Ok(Step::Answer {
        status,
        headers,
        body,
    })
}

fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return Err(format!("invalid base64 byte {c:#x}")),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from(acc >> bits).expect("one byte"));
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

struct Recorded {
    method: String,
    /// The request target: path and query.
    path: String,
    /// Lowercase names; repeated headers joined with `, `.
    headers: HashMap<String, String>,
    body: Vec<u8>,
    /// When the request head reached the server.
    at: Instant,
}

type Requests = Arc<Mutex<Vec<Recorded>>>;

struct MockServer {
    origin: String,
    requests: Requests,
    accept: tokio::task::JoinHandle<()>,
}

impl MockServer {
    async fn start(steps: Vec<Step>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock");
        let origin = format!("http://{}", listener.local_addr().expect("mock addr"));
        let requests: Requests = Arc::default();
        let steps = Arc::new(steps);
        let accept = {
            let (requests, origin) = (Arc::clone(&requests), origin.clone());
            tokio::spawn(async move {
                // Dropping the set (when this task is aborted) aborts every
                // connection, hung ones included.
                let mut connections = tokio::task::JoinSet::new();
                while let Ok((stream, _)) = listener.accept().await {
                    connections.spawn(serve_connection(
                        stream,
                        Arc::clone(&steps),
                        Arc::clone(&requests),
                        origin.clone(),
                    ));
                }
            })
        };
        Self {
            origin,
            requests,
            accept,
        }
    }

    fn close(self) -> Vec<Recorded> {
        self.accept.abort();
        let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *requests)
    }
}

async fn serve_connection(
    mut stream: TcpStream,
    steps: Arc<Vec<Step>>,
    requests: Requests,
    origin: String,
) {
    let mut buf = Vec::new();
    loop {
        let Some(request) = read_request(&mut stream, &mut buf).await else {
            return;
        };
        let index = {
            let mut recorded = requests.lock().unwrap_or_else(PoisonError::into_inner);
            recorded.push(request);
            recorded.len() - 1
        };
        let written = match steps.get(index) {
            // More requests than the case has answers: make it visible in the diff.
            None => {
                let body = Body::Json(json!({ "error": "MOCK_EXHAUSTED" }));
                write_answer(&mut stream, 599, &[], &body, &origin).await
            }
            // Dropping the stream closes the connection without an answer.
            Some(Step::Drop) => return,
            Some(Step::Hang) => std::future::pending().await,
            Some(Step::Answer {
                status,
                headers,
                body,
            }) => write_answer(&mut stream, *status, headers, body, &origin).await,
        };
        if written.is_err() {
            return;
        }
    }
}

/// Reads one HTTP/1.1 request; `None` once the client closes the connection.
async fn read_request(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Option<Recorded> {
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        let mut chunk = [0u8; 8192];
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let at = Instant::now();
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    buf.drain(..head_end + 4);
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split(' ');
    let method = request_line.next()?.to_owned();
    let path = request_line.next()?.to_owned();
    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        let (name, value) = line.split_once(':')?;
        headers
            .entry(name.trim().to_ascii_lowercase())
            .and_modify(|v| {
                v.push_str(", ");
                v.push_str(value.trim());
            })
            .or_insert_with(|| value.trim().to_owned());
    }
    // reqwest sends a Content-Length for every body the SDK builds.
    let length: usize = headers
        .get("content-length")
        .map_or(Some(0), |v| v.parse().ok())?;
    while buf.len() < length {
        let mut chunk = [0u8; 8192];
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = buf.drain(..length).collect();
    Some(Recorded {
        method,
        path,
        headers,
        body,
        at,
    })
}

async fn write_answer(
    stream: &mut TcpStream,
    status: u16,
    headers: &[(String, String)],
    body: &Body,
    origin: &str,
) -> std::io::Result<()> {
    let mut head_lines = Vec::new();
    for (name, value) in headers {
        let value = substitute_str(value, origin).map_err(std::io::Error::other)?;
        head_lines.push((name.clone(), value));
    }
    let has = |name: &str| head_lines.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
    let bytes: Vec<u8> = match body {
        Body::Empty => Vec::new(),
        Body::Json(v) => {
            let v = substitute(v, origin).map_err(std::io::Error::other)?;
            if !has("content-type") {
                head_lines.push(("content-type".into(), "application/json".into()));
            }
            serde_json::to_vec(&v).map_err(std::io::Error::other)?
        }
        Body::Text(t) => substitute_str(t, origin)
            .map_err(std::io::Error::other)?
            .into_bytes(),
        Body::Bytes(b) => b.clone(),
    };
    let reason = http::StatusCode::from_u16(status)
        .ok()
        .and_then(|s| s.canonical_reason())
        .unwrap_or("Unknown");
    let mut out = format!("HTTP/1.1 {status} {reason}\r\n");
    for (name, value) in &head_lines {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str(&format!("content-length: {}\r\n\r\n", bytes.len()));
    stream.write_all(out.as_bytes()).await?;
    stream.write_all(&bytes).await?;
    stream.flush().await
}

// ---------------------------------------------------------------------------
// Normalizations (policy.normalizations): the only rewrites applied to a result
// ---------------------------------------------------------------------------

/// N-DURATION-MS.
fn millis(d: Duration) -> u64 {
    // Rounded, so a 999.9 ms gap is the 1000 ms it was asked to be.
    let ms = (d.as_secs_f64() * 1000.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ms = ms as u64;
    ms
}

/// N-BYTES.
fn bytes_value(data: &[u8]) -> Value {
    let digest = ring::digest::digest(&ring::digest::SHA256, data);
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    json!({ "sha256": hex, "length": data.len() })
}

/// N-DESCRIPTOR: the fields of sdk-specification.md §7.1. An empty `storage`
/// (the API sent none) is left out, and a `None` `delete_after` with it.
fn descriptor_value(d: &DocumentDescriptor) -> Value {
    let mut value = json!({
        "documentId": d.document_id,
        "organizationId": d.organization_id,
        "projectId": d.project_id,
        "projectSlug": d.project_slug,
        "templateId": d.template_id,
        "templateSlug": d.template_slug,
        "environment": d.environment,
        "apiKeyId": d.api_key_id,
        "format": d.format,
        "orientation": d.orientation,
        "locale": d.locale,
        "pageCount": d.page_count,
        "sizeBytes": d.size_bytes,
        "sha256": d.sha256,
        "createdAt": d.created_at,
        "metadata": d.metadata,
        "presignedPdfUrl": d.presigned_pdf_url,
        "expiresAt": d.expires_at,
        "deleteAfter": d.delete_after,
        "storage": d.storage,
    });
    if let Some(diagnostics) = &d.diagnostics {
        value["diagnostics"] = json!(diagnostics);
    }
    if d.storage.is_empty() {
        let fields = value.as_object_mut().expect("an object");
        fields.remove("storage");
        if d.delete_after.is_none() {
            fields.remove("deleteAfter");
        }
    }
    value
}

/// N-PROOF: `{ proof, jws }` with the fields of sdk-specification.md §7.7.
fn proof_value(r: &DocumentProofResult) -> Value {
    let p = &r.proof;
    json!({
        "proof": {
            "iss": p.iss,
            "iat": p.iat,
            "type": p.proof_type,
            "version": p.version,
            "document": {
                "id": p.document.id,
                "organizationId": p.document.organization_id,
                "projectId": p.document.project_id,
                "projectSlug": p.document.project_slug,
                "templateSlug": p.document.template_slug,
                "environment": p.document.environment,
                "createdAt": p.document.created_at,
                "pageCount": p.document.page_count,
                "sizeBytes": p.document.size_bytes,
                "format": p.document.format,
                "state": p.document.state,
            },
            "hashes": {
                "pdfSha256": p.hashes.pdf_sha256,
                "dataSha256": p.hashes.data_sha256,
                "bundleHash": p.hashes.bundle_hash,
            },
            "engineVersion": p.engine_version,
        },
        "jws": r.jws,
    })
}

/// N-VERIFY: `{ matches }` with the fields of sdk-specification.md §7.8.
fn verify_value(r: &VerifyResult) -> Value {
    let matches: Vec<Value> = r
        .matches
        .iter()
        .map(|m| {
            json!({
                "documentId": m.document_id,
                "projectSlug": m.project_slug,
                "templateSlug": m.template_slug,
                "environment": m.environment,
                "createdAt": m.created_at,
                "state": m.state,
            })
        })
        .collect();
    json!({ "matches": matches })
}

/// N-IDENTITY: `{ auth, key, org }` with the fields of sdk-specification.md §7.9.
fn identity_value(me: &WhoAmI) -> Value {
    json!({
        "auth": {
            "mode": me.auth.mode,
            "keyType": me.auth.key_type,
            "environment": me.auth.environment,
            "role": me.auth.role,
            "expiresAt": me.auth.expires_at,
            "projects": me.auth.projects,
            "serviceAccount": me.auth.service_account.as_ref().map(|a| json!({
                "id": a.id,
                "name": a.name,
            })),
        },
        "key": me.key.as_ref().map(|k| json!({
            "id": k.id,
            "name": k.name,
            "prefix": k.prefix,
            "preview": k.preview,
            "createdAt": k.created_at,
            "lastUsedAt": k.last_used_at,
        })),
        "org": me.org.as_ref().map(|o| json!({
            "id": o.id,
            "slug": o.slug,
            "name": o.name,
            "tier": o.tier,
            "lifecycleStatus": o.lifecycle_status,
        })),
    })
}

/// N-THUMBS-ARRAY: the SDK already returns the unwrapped array.
fn thumbnail_value(t: &Thumbnail) -> Value {
    json!({
        "page": t.page,
        "width": t.width,
        "height": t.height,
        "contentType": t.content_type,
        "data": t.data,
    })
}

/// N-STATUS-NULL, N-REQID-NULL.
fn error_value(err: &Error) -> Value {
    json!({
        "code": err.code(),
        "status": err.status(),
        "message": err.message(),
        "requestId": err.request_id(),
        "retryable": err.is_retryable(),
        "isAuthError": err.is_auth_error(),
        "isRateLimitError": err.is_rate_limit_error(),
        "isValidationError": err.is_validation_error(),
        "isNetworkError": err.is_network_error(),
    })
}

// ---------------------------------------------------------------------------
// Calling the SDK
// ---------------------------------------------------------------------------

fn string_field(value: &Value, what: &str) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{what} must be a string, got {value}"))
}

fn typed<T: serde::de::DeserializeOwned>(value: &Value, what: &str) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| format!("{what}: {e}"))
}

fn render_input(value: Option<&Value>) -> Result<RenderInput, String> {
    let obj = value
        .and_then(Value::as_object)
        .ok_or("call.args[0] must be a render input object")?;
    let mut input = RenderInput::default();
    for (key, v) in obj {
        match key.as_str() {
            "project" => input.project = string_field(v, "project")?,
            "template" => input.template = string_field(v, "template")?,
            "data" => input.data = v.clone(),
            "format" => input.format = Some(typed::<PageFormat>(v, "format")?),
            "orientation" => input.orientation = Some(typed::<Orientation>(v, "orientation")?),
            "locale" => input.locale = Some(string_field(v, "locale")?),
            "metadata" => input.metadata = Some(typed::<RenderMetadata>(v, "metadata")?),
            other => return Err(format!("{other} is not a RenderInput field")),
        }
    }
    Ok(input)
}

fn thumbnail_options(value: Option<&Value>) -> Result<Option<ThumbnailOptions>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let obj = value
        .as_object()
        .ok_or("call.args[1] must be a thumbnail options object")?;
    let mut options = ThumbnailOptions::new();
    for (key, v) in obj {
        match key.as_str() {
            "shortSide" => options.short_side = Some(typed(v, "shortSide")?),
            "width" => {
                #[allow(deprecated)]
                {
                    options.width = Some(typed(v, "width")?);
                }
            }
            "format" => options.format = Some(typed::<ThumbnailFormat>(v, "format")?),
            "quality" => options.quality = Some(typed(v, "quality")?),
            "pages" => options.pages = Some(typed(v, "pages")?),
            other => return Err(format!("{other} is not a ThumbnailOptions field")),
        }
    }
    Ok(Some(options))
}

/// `call.args[0]` as a string: a document id, or a hash for `documents.verify`.
fn str_arg(args: &[Value]) -> Result<String, String> {
    string_field(args.first().unwrap_or(&Value::Null), "call.args[0]")
}

/// Calls `$call.method` on either client, which share their method names:
/// `$($wait)*` is `.await` for the async one and nothing for the blocking one,
/// and `$pdf_stream` reads the client's stream to its end. The outer error is
/// the harness's (a case this file cannot express); the inner result is the
/// SDK's, normalized.
macro_rules! call_sdk {
    ($client:ident, $call:ident, $pdf_stream:ident, $($wait:tt)*) => {{
        let args = &$call.args;
        Ok(match $call.method.as_str() {
            "render.pdf" => {
                let input = render_input(args.first())?;
                $client.render.pdf(input) $($wait)* .map(|b| bytes_value(&b))
            }
            "render.pdfStream" => {
                let input = render_input(args.first())?;
                $pdf_stream($client, input) $($wait)* ?
            }
            "render.document" => {
                let input = render_input(args.first())?;
                $client
                    .render
                    .document(input) $($wait)*
                    .map(|d| descriptor_value(&d))
            }
            "documents.get" => $client
                .documents
                .get(&str_arg(args)?) $($wait)*
                .map(|d| descriptor_value(&d)),
            // N-PROOF
            "documents.proof" => $client
                .documents
                .proof(&str_arg(args)?) $($wait)*
                .map(|r| proof_value(&r)),
            // N-VERIFY
            "documents.verify" => $client
                .documents
                .verify(&str_arg(args)?) $($wait)*
                .map(|r| verify_value(&r)),
            // N-PREVIEW
            "documents.preview" => $client
                .documents
                .preview(&str_arg(args)?) $($wait)*
                .map(|p| json!({ "html": p.html, "pageCount": p.page_count })),
            // N-PREVIEW
            "render.preview" => {
                let input = render_input(args.first())?;
                $client
                    .render
                    .preview(input) $($wait)*
                    .map(|p| json!({ "html": p.html, "pageCount": p.page_count }))
            }
            // N-IDENTITY
            "auth.whoami" => $client.auth.whoami() $($wait)* .map(|me| identity_value(&me)),
            "documents.thumbnails" => {
                let options = thumbnail_options(args.get(1))?;
                $client
                    .documents
                    .thumbnails(&str_arg(args)?, options) $($wait)*
                    .map(|t| Value::Array(t.iter().map(thumbnail_value).collect()))
            }
            // N-DELETE-NULL
            "documents.delete" => $client
                .documents
                .delete(&str_arg(args)?) $($wait)*
                .map(|()| Value::Null),
            other => return Err(format!("unknown SDK method in the contract: {other}")),
        })
    }};
}

async fn read_stream(
    client: &PoliPage,
    input: RenderInput,
) -> Result<Result<Value, Error>, String> {
    Ok(match client.render.pdf_stream(input).await {
        Err(e) => Err(e),
        Ok(mut stream) => {
            let mut data = Vec::new();
            let mut failure = None;
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => data.extend_from_slice(&bytes),
                    Err(e) => {
                        failure = Some(e);
                        break;
                    }
                }
            }
            failure.map_or_else(|| Ok(bytes_value(&data)), Err)
        }
    })
}

#[cfg(feature = "blocking")]
fn read_stream_blocking(
    client: &blocking::PoliPage,
    input: RenderInput,
) -> Result<Result<Value, Error>, String> {
    Ok(match client.render.pdf_stream(input) {
        Err(e) => Err(e),
        Ok(mut reader) => {
            let mut data = Vec::new();
            match reader.read_to_end(&mut data) {
                Ok(_) => Ok(bytes_value(&data)),
                Err(e) => Err(e
                    .downcast::<Error>()
                    .map_err(|e| format!("the reader failed without an SDK error: {e}"))?),
            }
        }
    })
}

async fn invoke(client: &PoliPage, call: &SdkCall) -> Result<Result<Value, Error>, String> {
    call_sdk!(client, call, read_stream, .await)
}

#[cfg(feature = "blocking")]
fn invoke_blocking(
    client: &blocking::PoliPage,
    call: &SdkCall,
) -> Result<Result<Value, Error>, String> {
    call_sdk!(client, call, read_stream_blocking,)
}

/// `invoke_blocking` on a thread outside the case's runtime, which keeps
/// serving the mock: the blocking client has its own runtime, and can neither
/// run nor be dropped inside another one.
#[cfg(feature = "blocking")]
async fn invoke_on_thread(
    client: blocking::PoliPage,
    call: SdkCall,
) -> Result<Result<Value, Error>, String> {
    let (done, outcome) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || done.send(invoke_blocking(&client, &call)));
    outcome
        .await
        .map_err(|_| "the blocking call panicked".to_owned())?
}

// ---------------------------------------------------------------------------
// Running and comparing one case
// ---------------------------------------------------------------------------

/// The client a case runs on.
#[derive(Clone, Copy, PartialEq)]
enum Client {
    Async,
    #[cfg(feature = "blocking")]
    Blocking,
}

const CLIENTS: &[Client] = &[
    Client::Async,
    #[cfg(feature = "blocking")]
    Client::Blocking,
];

impl Client {
    /// The name of the case's test on this client.
    fn trial_name(self, id: &str) -> String {
        match self {
            Client::Async => id.to_owned(),
            #[cfg(feature = "blocking")]
            Client::Blocking => format!("{id}::blocking"),
        }
    }
}

/// A built client of either kind.
enum Built {
    Async(PoliPage),
    #[cfg(feature = "blocking")]
    Blocking(blocking::PoliPage),
}

fn uuid_v4() -> Regex {
    Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
        .expect("uuid regex")
}

/// What `expect.requests[].headers` expects, as observed: each header whose
/// value matches its regular expression shows that expression, so it compares
/// equal. The `User-Agent` expression accepts any SDK, so it must also name
/// this one.
fn describe_headers(observed: &HashMap<String, String>, expected: &Map<String, Value>) -> Value {
    let described = expected.iter().map(|(name, pattern)| {
        let value = observed.get(&name.to_ascii_lowercase());
        let matches = value.is_some_and(|value| {
            let own = !name.eq_ignore_ascii_case("user-agent")
                || value.starts_with(&format!("poli-page-sdk-{SDK_NAME}/"));
            own && pattern
                .as_str()
                .and_then(|p| Regex::new(p).ok())
                .is_some_and(|p| p.is_match(value))
        });
        let shown = if matches {
            pattern.clone()
        } else {
            json!(value.map_or("absent", String::as_str))
        };
        (name.clone(), shown)
    });
    Value::Object(described.collect())
}

/// The recorded requests in the shape of `expect.requests`. A field that
/// breaks the expectation keeps the observed value, so the diff shows it.
fn describe_requests(recorded: &[Recorded], expected: &[Value], api_key: &str) -> Value {
    let uuid = uuid_v4();
    let mut first_key: Option<&str> = None;
    let mut out = Vec::new();
    for (i, req) in recorded.iter().enumerate() {
        let want = expected.get(i);
        let auth = match req.headers.get("authorization") {
            None => "none".to_owned(),
            Some(v) if *v == format!("Bearer {api_key}") => "bearer".to_owned(),
            Some(v) => format!("unexpected Authorization: {v}"),
        };
        let idempotency_key = match req.headers.get("idempotency-key") {
            None => "absent".to_owned(),
            Some(key) if !uuid.is_match(key) => format!("not a lowercase UUID v4: {key}"),
            Some(key) => {
                let first = *first_key.get_or_insert(key.as_str());
                if key == first {
                    "stable".to_owned()
                } else {
                    format!("changed: {first} then {key}")
                }
            }
        };
        let mut entry = Map::new();
        entry.insert("method".into(), json!(req.method));
        entry.insert("path".into(), json!(req.path));
        entry.insert("auth".into(), json!(auth));
        entry.insert("idempotencyKey".into(), json!(idempotency_key));
        if want.is_some_and(|w| w.get("json").is_some()) {
            let body = serde_json::from_slice::<Value>(&req.body).unwrap_or_else(|_| {
                json!(format!(
                    "body is not JSON: {}",
                    String::from_utf8_lossy(&req.body)
                ))
            });
            entry.insert("json".into(), body);
        }
        if let Some(headers) = want.and_then(|w| w["headers"].as_object()) {
            entry.insert("headers".into(), describe_headers(&req.headers, headers));
        }
        if let Some(min) = want.and_then(|w| w.get("minGapMsBefore")) {
            let gap = i
                .checked_sub(1)
                .map_or(0, |p| millis(req.at.duration_since(recorded[p].at)));
            let ok = min.as_u64().is_some_and(|m| gap >= m);
            entry.insert(
                "minGapMsBefore".into(),
                if ok {
                    min.clone()
                } else {
                    json!(format!("only {gap} ms"))
                },
            );
        }
        out.push(Value::Object(entry));
    }
    Value::Array(out)
}

/// The observed events, with a delay inside an expected range shown as that
/// range (`max` is exclusive).
fn describe_events(actual: &[Value], expected: &[Value]) -> Value {
    let out = actual
        .iter()
        .enumerate()
        .map(|(i, event)| {
            let range = expected
                .get(i)
                .filter(|w| w["type"] == "retry" && event["type"] == "retry")
                .and_then(|w| w.get("delayMs"))
                .filter(|d| d.is_object());
            match (range, event["delayMs"].as_u64()) {
                (Some(range), Some(delay))
                    if range["min"].as_u64().is_some_and(|min| delay >= min)
                        && range["max"].as_u64().is_some_and(|max| delay < max) =>
                {
                    let mut shown = event.clone();
                    shown["delayMs"] = range.clone();
                    shown
                }
                _ => event.clone(),
            }
        })
        .collect();
    Value::Array(out)
}

struct Prefix<'a> {
    events: &'a [Value],
    requests: &'a [Value],
    check_result: bool,
}

/// Expectations cut at the `stop_after`-th retry event, when the call is
/// stopped there.
fn expected_prefix(c: &SdkCase, stop_after: Option<usize>) -> Result<Prefix<'_>, String> {
    let Some(stop) = stop_after else {
        return Ok(Prefix {
            events: &c.expect.events,
            requests: &c.expect.requests,
            check_result: true,
        });
    };
    let mut retries = 0;
    let end = c
        .expect
        .events
        .iter()
        .position(|e| {
            if e["type"] == "retry" {
                retries += 1;
            }
            e["type"] == "retry" && retries == stop
        })
        .ok_or_else(|| format!("stopAfterRetryEvents {stop}: the case has fewer retries"))?;
    let events = &c.expect.events[..=end];
    let attempts = events.iter().filter(|e| e["type"] == "request").count();
    Ok(Prefix {
        events,
        requests: &c.expect.requests[..attempts.min(c.expect.requests.len())],
        check_result: false,
    })
}

fn compare(what: &str, actual: &Value, expected: &Value, failures: &mut Vec<String>) {
    if actual != expected {
        failures.push(format!(
            "{what} differ\n--- expected\n{}\n--- actual\n{}",
            serde_json::to_string_pretty(expected).unwrap_or_default(),
            serde_json::to_string_pretty(actual).unwrap_or_default(),
        ));
    }
}

async fn run_case(c: &SdkCase, client: Client) -> Result<(), String> {
    if c.call.cancel_after_ms.is_some() {
        return Err("call.cancelAfterMs needs cancellation, which this SDK does not run".into());
    }
    let steps = c
        .responses
        .iter()
        .map(parse_step)
        .collect::<Result<Vec<_>, _>>()?;
    let stop_after = match client {
        Client::Async => c.stop_after_retry_events,
        // A blocking call cannot be abandoned: it runs to its end.
        #[cfg(feature = "blocking")]
        Client::Blocking => None,
    };
    let want = expected_prefix(c, stop_after)?;
    let server = MockServer::start(steps).await;
    let api_key = c.api_key.clone().unwrap_or_else(|| TEST_API_KEY.to_owned());

    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let stop = Arc::new(Notify::new());
    let retries = Arc::new(AtomicUsize::new(0));
    // Both builders share their setter names.
    macro_rules! build {
        ($builder:expr, $built:path) => {{
            let (on_request, on_retry) = (Arc::clone(&events), Arc::clone(&events));
            let stop = Arc::clone(&stop);
            let mut builder = $builder
                .api_key(api_key.clone())
                .base_url(server.origin.clone());
            if let Some(options) = &c.options {
                builder = builder
                    .max_retries(options.max_retries)
                    .retry_delay(Duration::from_millis(options.retry_delay_ms))
                    .timeout(Duration::from_millis(options.timeout_ms));
            }
            builder
                .on_request(move |e| {
                    let mut events = on_request.lock().unwrap_or_else(PoisonError::into_inner);
                    events.push(json!({ "type": "request", "attempt": e.attempt }));
                })
                .on_retry(move |e| {
                    let mut events = on_retry.lock().unwrap_or_else(PoisonError::into_inner);
                    events.push(json!({
                        "type": "retry",
                        "attempt": e.attempt,
                        "delayMs": millis(e.delay),
                    }));
                    if Some(retries.fetch_add(1, Ordering::SeqCst) + 1) == stop_after {
                        stop.notify_one();
                    }
                })
                .build()
                .map($built)
        }};
    }
    let built = match client {
        Client::Async => build!(PoliPage::builder(), Built::Async),
        #[cfg(feature = "blocking")]
        Client::Blocking => build!(blocking::PoliPage::builder(), Built::Blocking),
    };
    let mut call_duration = Duration::ZERO;
    let result = match built {
        Err(e) => Err(e),
        Ok(built) => {
            let call = SdkCall {
                method: c.call.method.clone(),
                args: c
                    .call
                    .args
                    .iter()
                    .map(|a| substitute(a, &server.origin))
                    .collect::<Result<_, _>>()?,
                cancel_after_ms: None,
            };
            // The clock starts once the mock listens and the client is built, right before
            // the call, and stops when the call has returned or failed (a pdfStream is
            // read to its end). `Instant` is monotonic.
            let started = Instant::now();
            let outcome = match built {
                // A stopped call is abandoned: dropping its future cancels it.
                // The stop branch is polled first, and a retry always yields
                // once (even with no delay), so no attempt starts after the
                // stop.
                Built::Async(client) => tokio::select! {
                    biased;
                    () = stop.notified() => Ok(Value::Null),
                    r = invoke(&client, &call) => r?,
                },
                #[cfg(feature = "blocking")]
                Built::Blocking(client) => invoke_on_thread(client, call).await?,
            };
            call_duration = started.elapsed();
            outcome
        }
    };
    let mock = server.origin.clone();
    let recorded = server.close();
    let result = match result {
        Ok(value) => json!({ "ok": true, "value": value }),
        Err(err) => json!({ "ok": false, "error": error_value(&err) }),
    };

    let mut failures = Vec::new();
    let expected_requests = substitute(&Value::Array(want.requests.to_vec()), &mock)?;
    compare(
        "requests",
        &describe_requests(&recorded, want.requests, &api_key),
        &expected_requests,
        &mut failures,
    );
    let actual_events = events
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    compare(
        "on_request / on_retry events",
        &describe_events(&actual_events, want.events),
        &Value::Array(want.events.to_vec()),
        &mut failures,
    );
    if let Some(min) = c.expect.min_call_ms {
        // N-DURATION-MS: the duration is compared in integer milliseconds.
        let took = millis(call_duration);
        if took < min {
            failures.push(format!("minCallMs: want at least {min} ms, only {took} ms"));
        }
    }
    if want.check_result {
        compare(
            "results",
            &result,
            &substitute(&c.expect.result, &mock)?,
            &mut failures,
        );
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n\n"))
    }
}

/// `run_case` on a runtime of its own, within `CASE_TIMEOUT`.
fn run_case_to_end(c: &SdkCase, client: Client) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| format!("tokio runtime: {e}"))?;
    runtime.block_on(async {
        tokio::time::timeout(CASE_TIMEOUT, run_case(c, client))
            .await
            .unwrap_or_else(|_| Err(format!("the case did not finish in {CASE_TIMEOUT:?}")))
    })
}

// ---------------------------------------------------------------------------
// Suite
// ---------------------------------------------------------------------------

fn failing(name: &str, message: String) -> Trial {
    Trial::test(name, move || Err(Failed::from(message)))
}

/// Why a case does not run on a client of this SDK, from its `requires`;
/// `None` when it runs.
fn not_run_reason(
    requires: &Value,
    runs_cancellation: bool,
    client: Client,
) -> Result<Option<&'static str>, String> {
    match typed::<Option<String>>(requires, "requires")?.as_deref() {
        None => Ok(None),
        Some("cancellation") if client != Client::Async => {
            Ok(Some("async only: the blocking client cannot cancel a call"))
        }
        Some("cancellation") if runs_cancellation => Ok(None),
        Some("cancellation") => Ok(Some(
            "needs cancellation, rust is not in policy.cancellationSdks",
        )),
        // The contract's README names the SDKs that reject an empty `project`
        // before any request; rust is not one.
        Some("localProjectCheck") => Ok(Some(
            "needs a local project check, which this SDK does not do",
        )),
        Some(other) => Err(format!("unknown case requirement: {other}")),
    }
}

/// Case test names: those that must pass, or those that did.
type Ids = BTreeSet<String>;

/// The required ids a full run did not see pass. A filtered, listed or
/// benchmark run leaves cases out on purpose, so none is missing from it.
fn not_passed<'a>(
    required: &'a Ids,
    passed: &Ids,
    args: &Arguments,
    filtered_out: u64,
) -> Vec<&'a String> {
    if filtered_out > 0 || args.list || args.bench {
        return Vec::new();
    }
    required.iter().filter(|id| !passed.contains(*id)).collect()
}

/// The tests, and the case ids that must all be in `passed` once they ran.
fn trials(passed: &Arc<Mutex<Ids>>) -> (Vec<Trial>, Ids) {
    let mut required = Ids::new();
    let Some(path) = std::env::var("POLI_CONTRACT")
        .ok()
        .filter(|p| !p.is_empty())
    else {
        let missing = failing(
            "api_contract::poli_contract_is_set",
            "POLI_CONTRACT is not set: give it the path of the contract.json of the commit \
             api-contract.pin names (CI: the \"API contract\" step, output `path`)"
                .into(),
        );
        return (vec![missing], required);
    };
    let contract = match load_contract(&path) {
        Ok(c) => c,
        Err(e) => return (vec![failing("api_contract::load", e)], required),
    };
    let runs_cancellation = contract
        .policy
        .cancellation_sdks
        .iter()
        .any(|s| s == SDK_NAME);

    let mut trials = Vec::new();
    let mut sdk_count = 0;
    let mut unknown_kinds = Vec::new();
    for raw in &contract.cases {
        let kind = raw["kind"].as_str().unwrap_or("<none>");
        let id = raw["id"].as_str().unwrap_or("<no id>").to_owned();
        match kind {
            "sdk" => {}
            "impl" => continue,
            other => {
                unknown_kinds.push(format!("{id}: {other}"));
                continue;
            }
        }
        sdk_count += 1;
        // Any placeholder anywhere in the case, answers never served
        // included, must be one the contract defines.
        let case = substitute(raw, "http://127.0.0.1:1")
            .and_then(|_| {
                serde_json::from_value::<SdkCase>(raw.clone())
                    .map_err(|e| format!("cannot read the case: {e}"))
            })
            .map(Arc::new);
        for &client in CLIENTS {
            let name = client.trial_name(&id);
            let not_run = not_run_reason(&raw["requires"], runs_cancellation, client);
            if let Ok(Some(reason)) = not_run {
                trials.push(
                    Trial::test(name, || Ok(()))
                        .with_kind(reason)
                        .with_ignored_flag(true),
                );
                continue;
            }
            required.insert(name.clone());
            match not_run.and_then(|_| case.clone()) {
                Err(e) => trials.push(failing(&name, e)),
                Ok(case) => {
                    let (passed, passed_name) = (Arc::clone(passed), name.clone());
                    trials.push(Trial::test(name, move || {
                        run_case_to_end(&case, client)?;
                        passed
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .insert(passed_name);
                        Ok(())
                    }));
                }
            }
        }
    }

    let docs_path = path.clone();
    trials.push(Trial::test(
        "api_docs::the_reference_covers_the_contract",
        move || docs::check(&docs_path).map_err(Failed::from),
    ));
    trials.push(Trial::test("api_docs::a_failing_check_runs_once", || {
        docs::runs_a_failing_python_command_once().map_err(Failed::from)
    }));
    trials.push(Trial::test(
        "api_docs::a_shallow_clone_gets_the_history",
        || docs::gets_the_history_of_a_shallow_clone().map_err(Failed::from),
    ));
    trials.push(Trial::test(
        "api_census::surface_matches_the_contract",
        move || census::check(&path).map_err(Failed::from),
    ));
    trials.push(Trial::test(
        "api_contract::has_sdk_cases_and_known_kinds",
        move || {
            if sdk_count == 0 {
                return Err("the contract has no kind \"sdk\" case".into());
            }
            if !unknown_kinds.is_empty() {
                return Err(format!(
                    "case kinds other than \"sdk\" and \"impl\": {unknown_kinds:?}"
                )
                .into());
            }
            Ok(())
        },
    ));
    trials.push(Trial::test(
        "api_contract::a_full_run_needs_every_required_id",
        || full_run_needs_every_required_id().map_err(Failed::from),
    ));
    trials.push(Trial::test(
        "api_contract::requires_decides_whether_a_case_runs",
        || requires_decides_whether_a_case_runs().map_err(Failed::from),
    ));
    trials.push(Trial::test(
        "api_contract::headers_must_match_and_name_this_sdk",
        || headers_must_match_and_name_this_sdk().map_err(Failed::from),
    ));
    let allowed = contract.policy.normalizations;
    trials.push(Trial::test(
        "api_contract::normalizations_are_allowed",
        move || {
            let disallowed: Vec<&str> = NORMALIZATIONS_USED
                .iter()
                .copied()
                .filter(|id| !allowed.iter().any(|a| a == id))
                .collect();
            if disallowed.is_empty() {
                Ok(())
            } else {
                Err(format!("normalizations the contract no longer allows: {disallowed:?}").into())
            }
        },
    ));
    let policy = PayloadPolicy {
        body: contract.policy.impl_error_body,
        statuses: contract.policy.impl_status_for_sdk_code,
        sdk_errors: contract.policy.sdk_errors,
    };
    trials.push(Trial::test(
        "api_contract::to_payload_matches_the_policy",
        move || to_payload_matches(policy).map_err(Failed::from),
    ));
    (trials, required)
}

/// `not_passed` only reports something once a required case is left out,
/// which the suite as it is never does.
fn full_run_needs_every_required_id() -> Result<(), String> {
    let ids = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect::<Ids>();
    let full = Arguments::default();
    let list = Arguments {
        list: true,
        ..Arguments::default()
    };
    let bench = Arguments {
        bench: true,
        ..Arguments::default()
    };
    let required = ids(&["a", "b"]);
    let table: [(&Arguments, u64, &[&str], &[&str]); 5] = [
        (&full, 0, &["a"], &["b"]),
        (&full, 0, &["a", "b"], &[]),
        (&full, 1, &["a"], &[]),
        (&list, 0, &[], &[]),
        (&bench, 0, &[], &[]),
    ];
    for (row, (args, filtered_out, passed, want)) in table.into_iter().enumerate() {
        let passed = ids(passed);
        let got = not_passed(&required, &passed, args, filtered_out);
        if got != want {
            return Err(format!("row {row}: missing {got:?}, not {want:?}"));
        }
    }
    Ok(())
}

fn requires_decides_whether_a_case_runs() -> Result<(), String> {
    // (client, requires, rust runs cancellation, runs / left out / fails)
    let table = [
        (Client::Async, Value::Null, false, "runs"),
        (Client::Async, json!("cancellation"), true, "runs"),
        (Client::Async, json!("cancellation"), false, "left out"),
        (Client::Async, json!("localProjectCheck"), false, "left out"),
        (Client::Async, json!("telepathy"), false, "fails"),
        (Client::Async, json!(["cancellation"]), false, "fails"),
        #[cfg(feature = "blocking")]
        (Client::Blocking, Value::Null, false, "runs"),
        #[cfg(feature = "blocking")]
        (Client::Blocking, json!("cancellation"), true, "left out"),
        #[cfg(feature = "blocking")]
        (
            Client::Blocking,
            json!("localProjectCheck"),
            false,
            "left out",
        ),
        #[cfg(feature = "blocking")]
        (Client::Blocking, json!("telepathy"), false, "fails"),
    ];
    for (client, requires, runs_cancellation, want) in table {
        let got = match not_run_reason(&requires, runs_cancellation, client) {
            Ok(None) => "runs",
            Ok(Some(_)) => "left out",
            Err(_) => "fails",
        };
        if got != want {
            let name = client.trial_name("case");
            return Err(format!("{name}, requires {requires}: {got}, not {want}"));
        }
    }
    Ok(())
}

/// The suite's one case with `headers` passes, so `describe_headers` never
/// reports anything there.
fn headers_must_match_and_name_this_sdk() -> Result<(), String> {
    let pattern = "^poli-page-sdk-(node|rust)/[0-9.]+$";
    // (the header sent, what is shown)
    let table = [
        (Some("poli-page-sdk-rust/1.2.3"), pattern),
        (Some("poli-page-sdk-node/1.2.3"), "poli-page-sdk-node/1.2.3"),
        (Some("poli-page-sdk-rust/next"), "poli-page-sdk-rust/next"),
        (None, "absent"),
    ];
    let expected = Map::from_iter([("User-Agent".to_owned(), json!(pattern))]);
    for (sent, want) in table {
        let observed = sent
            .map(|v| ("user-agent".to_owned(), v.to_owned()))
            .into_iter()
            .collect();
        let got = describe_headers(&observed, &expected);
        if got != json!({ "User-Agent": want }) {
            return Err(format!("{sent:?}: {got}, not {want}"));
        }
    }
    Ok(())
}

/// An error of each SDK code the policy names, built the way the SDK builds
/// it, with `status` for a code that carries the API's.
fn sdk_error(code: &str, status: u16) -> Option<Error> {
    Some(match code {
        "network_error" => Error::Connection {
            message: "Network request failed".into(),
            source: "refused".into(),
        },
        "timeout" => Error::Timeout {
            timeout: Duration::from_millis(1000),
        },
        "invalid_response" => Error::InvalidResponse {
            status,
            request_id: Some("req_1".into()),
            source: None,
        },
        "io_error" => Error::Io {
            path: "out.pdf".into(),
            source: std::io::Error::other("disk full"),
        },
        _ => return None,
    })
}

/// The parts of the policy `to_payload()` and the SDK codes answer to.
struct PayloadPolicy {
    body: Option<Vec<String>>,
    statuses: Option<BTreeMap<String, u16>>,
    sdk_errors: Option<BTreeMap<String, SdkErrorPolicy>>,
}

/// `to_payload()` against `policy.implErrorBody`,
/// `policy.implStatusForSdkCode` and the messages of `policy.sdkErrors`.
fn to_payload_matches(policy: PayloadPolicy) -> Result<(), String> {
    let body = policy
        .body
        .ok_or("the contract has no policy.implErrorBody")?;
    let statuses = policy
        .statuses
        .ok_or("the contract has no policy.implStatusForSdkCode")?;
    let sdk_errors = policy
        .sdk_errors
        .ok_or("the contract has no policy.sdkErrors")?;
    let mut problems = Vec::new();

    let payload = serde_json::to_value(Error::Aborted.to_payload()).map_err(|e| e.to_string())?;
    let mut keys: Vec<&str> = payload
        .as_object()
        .ok_or("to_payload() is not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    let mut want: Vec<&str> = body.iter().map(String::as_str).collect();
    keys.sort_unstable();
    want.sort_unstable();
    if keys != want {
        problems.push(format!(
            "to_payload() keys {keys:?}, the contract's {want:?}"
        ));
    }

    for (code, status) in &statuses {
        match sdk_error(code, 200) {
            None => problems.push(format!("implStatusForSdkCode names {code}: add it here")),
            Some(err) => {
                let got = err.to_payload().status;
                if got != Some(*status) {
                    problems.push(format!("{code}: to_payload() status {got:?}, not {status}"));
                }
            }
        }
    }

    // The messages with no placeholder but `{status}`, `{timeoutMs}` or
    // `{reason}`, for the codes built here.
    for (code, policy) in &sdk_errors {
        let Some(err) = sdk_error(code, 200) else {
            continue;
        };
        let want = policy
            .message
            .replace("{status}", "200")
            .replace("{timeoutMs}", "1000")
            .replace("{reason}", "out.pdf: disk full");
        if err.message() != want {
            problems.push(format!("{code}: message {:?}, not {want:?}", err.message()));
        }
        if err.code() != code {
            problems.push(format!("{code}: code() is {}", err.code()));
        }
    }

    // The file helper's read failure: `readMessage`, same code and no status.
    let read_message = sdk_errors
        .get("io_error")
        .and_then(|policy| policy.read_message.as_deref())
        .ok_or("the contract has no policy.sdkErrors.io_error.readMessage")?;
    let read = Error::Read {
        path: "in.pdf".into(),
        source: std::io::Error::other("no such file"),
    };
    let want = read_message.replace("{reason}", "in.pdf: no such file");
    if read.message() != want {
        problems.push(format!(
            "io_error: read message {:?}, not {want:?}",
            read.message()
        ));
    }
    if read.code() != "io_error" {
        problems.push(format!("io_error: read code() is {}", read.code()));
    }
    if read.to_payload().status.is_some() {
        problems.push("io_error: a read failure has a status".to_owned());
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn main() {
    let args = Arguments::from_args();
    let passed = Arc::default();
    let (trials, required) = trials(&passed);
    let conclusion = libtest_mimic::run(&args, trials);
    let passed = passed.lock().unwrap_or_else(PoisonError::into_inner);
    let missing = not_passed(&required, &passed, &args, conclusion.num_filtered_out);
    if !missing.is_empty() {
        eprintln!(
            "{} of the {} contract cases to run did not pass: {missing:?}",
            missing.len(),
            required.len()
        );
        // libtest's exit code for a failed run.
        std::process::exit(101);
    }
    conclusion.exit();
}
