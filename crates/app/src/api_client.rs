//! Client for the Luncher server's HTTP API.

use std::future::Future;
use std::pin::Pin;

use luncher_api::HealthResponse;

/// A boxed, sendable future, so that [`ApiClient`] can be used as a trait object.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Calls to the Luncher server. Production uses [`HttpApiClient`]; tests can inject fakes.
/// The app holds it in managed state as a [`SharedApiClient`].
pub trait ApiClient {
    /// Base URL of the server this client talks to.
    fn server_url(&self) -> &str;

    /// `GET /health`. Errors carry a human-readable reason.
    fn health(&self) -> BoxFuture<'_, Result<HealthResponse, String>>;
}

/// The [`ApiClient`] the app registers in Tauri managed state.
pub type SharedApiClient = Box<dyn ApiClient + Send + Sync>;

/// [`ApiClient`] over HTTP with `reqwest`.
pub struct HttpApiClient {
    base_url: String,
    http: reqwest::Client,
}

impl HttpApiClient {
    /// `base_url` has no trailing slash, for example `http://127.0.0.1:8787`.
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            http: reqwest::Client::new(),
        }
    }
}

impl ApiClient for HttpApiClient {
    fn server_url(&self) -> &str {
        &self.base_url
    }

    fn health(&self) -> BoxFuture<'_, Result<HealthResponse, String>> {
        Box::pin(async move {
            let response = self
                .http
                .get(format!("{}/health", self.base_url))
                .timeout(std::time::Duration::from_secs(3))
                .send()
                .await
                .map_err(|error| error.to_string())?
                .error_for_status()
                .map_err(|error| error.to_string())?;
            response.json().await.map_err(|error| error.to_string())
        })
    }
}
