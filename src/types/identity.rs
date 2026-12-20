//! The identity `auth.whoami` answers with (sdk-specification.md §7.9).
//!
//! `mode`, `key_type` and `role` are open sets: a plain `String` carries any
//! value the API sends. A field this SDK does not know is dropped; so is the
//! API's `user` field, which only a dashboard session has and an API key never
//! does.
//!
//! Every type here is `#[non_exhaustive]`: read the fields, do not build them
//! or match them exhaustively.
//!
//! ```compile_fail,E0639
//! let _ = poli_page::WhoAmIServiceAccount { id: String::new(), name: String::new() };
//! ```

use serde::Deserialize;

/// The identity of the credential that signed the request.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct WhoAmI {
    /// How the request was authenticated.
    pub auth: WhoAmIAuth,
    /// The API key used; `None` when the request was not made with one.
    pub key: Option<WhoAmIKey>,
    /// The organization the credential acts for; `None` when it has none.
    pub org: Option<WhoAmIOrg>,
}

/// How a request was authenticated and what its credential may reach.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct WhoAmIAuth {
    /// `api-key` or `session` today; an open set.
    pub mode: String,
    /// `standard` or `service` today; `None` for a session.
    pub key_type: Option<String>,
    /// Name of the key's environment; `None` for a session.
    pub environment: Option<String>,
    /// `owner`, `admin` or `developer` today; `None` when the credential has
    /// no role.
    pub role: Option<String>,
    /// Expiry of the credential (ISO 8601 string; not parsed), if it has one.
    pub expires_at: Option<String>,
    /// The project slugs the credential is restricted to; `None` when it is
    /// not restricted.
    pub projects: Option<Vec<String>>,
    /// The service account behind a service key; `None` otherwise.
    pub service_account: Option<WhoAmIServiceAccount>,
}

/// The service account behind a service key.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct WhoAmIServiceAccount {
    /// Service account id.
    pub id: String,
    /// Service account name.
    pub name: String,
}

/// The API key that signed the request. Never holds the secret: `preview` is
/// its masked form.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct WhoAmIKey {
    /// Key id.
    pub id: String,
    /// Key name.
    pub name: String,
    /// The key's leading characters, such as `pp_sandbox_`.
    pub prefix: String,
    /// The masked key, such as `pp_sandbox_3f9a...d7e8`.
    pub preview: String,
    /// Creation time (ISO 8601 string; not parsed).
    pub created_at: String,
    /// Last use (ISO 8601 string; not parsed); `None` when never used.
    pub last_used_at: Option<String>,
}

/// The organization a credential acts for.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "camelCase")]
pub struct WhoAmIOrg {
    /// Organization id.
    pub id: String,
    /// Organization slug.
    pub slug: String,
    /// Organization name.
    pub name: String,
    /// Plan tier. An open set.
    pub tier: String,
    /// Lifecycle status, `active` for a live organization. An open set.
    pub lifecycle_status: String,
}
