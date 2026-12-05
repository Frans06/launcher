//! Client for the Luncher server's HTTP API.

use std::future::Future;

use luncher_api::HealthResponse;

/// Calls to the Luncher server. Production uses [`HttpApiClient`]; tests can inject fakes.
pub trait ApiClient {
    /// Base URL of the server this client talks to.
    fn server_url(&self) -> &str;

    /// `GET /health`. Errors carry a human-readable reason.
    fn health(&self) -> impl Future<Output = Result<HealthResponse, String>> + Send;
}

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

    async fn health(&self) -> Result<HealthResponse, String> {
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
    }
}
