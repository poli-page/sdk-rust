//! The `auth` namespace — `client.auth.whoami`.

use std::sync::Arc;

use http::Method;

use crate::client::{ClientInner, HttpAttempt};
use crate::internal::constants::PATH_ME;
use crate::{Error, WhoAmI};

/// The `client.auth` namespace. Cheap to clone — internally an
/// `Arc<ClientInner>`.
#[derive(Clone)]
#[must_use = "an Auth handle is only useful when one of its methods is called"]
pub struct Auth {
    inner: Arc<ClientInner>,
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Auth").finish_non_exhaustive()
    }
}

impl Auth {
    pub(crate) fn new(inner: Arc<ClientInner>) -> Self {
        Self { inner }
    }

    /// Identify the credential the client signs its requests with: how it
    /// authenticated, the API key (never its secret) and the organization.
    /// GETs `/v1/me`. Use it to check a key before a first render.
    ///
    /// # Errors
    ///
    /// - [`Error::Auth`] when the key is missing, invalid or expired
    ///   (`MISSING_API_KEY`, `INVALID_API_KEY`, `API_KEY_EXPIRED`), or the
    ///   account is scheduled for deletion.
    /// - [`Error::PermissionDenied`] (`NOT_A_MEMBER`, `MFA_ENROLMENT_REQUIRED`).
    /// - [`Error::BadRequest`] (`MISSING_ORG_CONTEXT`, `VALIDATION_ERROR`).
    /// - [`Error::Api`] for any other 4xx/5xx after retries are exhausted.
    /// - [`Error::InvalidResponse`] when a 2xx answer's body is not JSON.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use poli_page::PoliPage;
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = PoliPage::new("pp_sandbox_...")?;
    /// let me = client.auth.whoami().await?;
    /// println!("{} key, org {:?}", me.auth.mode, me.org.map(|o| o.slug));
    /// # Ok(()) }
    /// ```
    pub async fn whoami(&self) -> Result<WhoAmI, Error> {
        let attempt = HttpAttempt {
            method: Method::GET,
            path: PATH_ME,
            body: None,
            idempotency_key: None,
            timeout: None,
        };
        let resp = self.inner.execute(attempt).await?;
        self.inner.decode_json(&resp, "response body")
    }
}
