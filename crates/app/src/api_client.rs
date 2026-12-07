//! Client for the Luncher server's HTTP API.

use std::future::Future;
use std::pin::Pin;

use luncher_api::{ErrorBody, ErrorCode, HealthResponse, Member, SignInRequest, SignInResponse};

/// A boxed, sendable future, so that [`ApiClient`] can be used as a trait object.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Calls to the Luncher server. Production uses [`HttpApiClient`]; tests can inject fakes.
/// The app holds it in managed state as a [`SharedApiClient`].
pub trait ApiClient {
    /// Base URL of the server this client talks to.
    fn server_url(&self) -> &str;

    /// `GET /health`. Errors carry a human-readable reason.
    fn health(&self) -> BoxFuture<'_, Result<HealthResponse, String>>;

    /// `POST /v1/sign-in`.
    fn sign_in(&self, request: SignInRequest) -> BoxFuture<'_, Result<SignInResponse, ApiError>>;

    /// `GET /v1/me` with the session `token`.
    fn me(&self, token: String) -> BoxFuture<'_, Result<Member, ApiError>>;

    /// Sends `method` to `path` (starting with `/`) with the session `token` and `body` as
    /// JSON, and returns the status and body text. Only a request that got no answer is an
    /// error, [`ApiError::Unreachable`]; read the answer with [`parse_response`].
    fn send(
        &self,
        method: HttpMethod,
        path: String,
        token: String,
        body: Option<String>,
    ) -> BoxFuture<'_, Result<(u16, String), ApiError>>;
}

/// Methods [`ApiClient::send`] uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
}

/// How long the app waits for any server answer.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// The [`ApiClient`] the app registers in Tauri managed state.
pub type SharedApiClient = Box<dyn ApiClient + Send + Sync>;

/// Why a call to an authenticated or sign-in route failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// The email or password is wrong.
    InvalidCredentials,
    /// The session token was refused: the member must sign in again.
    Unauthorized,
    /// The server refused the request for now because of too many attempts (HTTP 429).
    RateLimited,
    /// No answer from the server. Carries the transport error.
    Unreachable(String),
    /// The server refused the request and said why. Carries the server's message.
    Rejected(String),
    /// The server answered with an error it did not explain, or an unexpected body.
    Server(String),
}

/// Maps a response status and body to the route's wire type or an [`ApiError`].
pub fn parse_response<T: serde::de::DeserializeOwned>(
    status: u16,
    body: &str,
) -> Result<T, ApiError> {
    if (200..300).contains(&status) {
        return serde_json::from_str(body)
            .map_err(|error| ApiError::Server(format!("unexpected response: {error}")));
    }
    if status == 429 {
        return Err(ApiError::RateLimited);
    }
    match serde_json::from_str::<ErrorBody>(body) {
        Ok(ErrorBody {
            code: ErrorCode::InvalidCredentials,
            ..
        }) => Err(ApiError::InvalidCredentials),
        Ok(ErrorBody {
            code: ErrorCode::Unauthorized,
            ..
        }) => Err(ApiError::Unauthorized),
        Ok(ErrorBody { message, .. }) => Err(ApiError::Rejected(message)),
        Err(_) => Err(ApiError::Server(format!("HTTP {status}"))),
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::InvalidCredentials => f.write_str("Email or password is wrong."),
            ApiError::Unauthorized => f.write_str("Your session has ended. Sign in again."),
            ApiError::RateLimited => f.write_str("Too many attempts. Try again later."),
            ApiError::Unreachable(reason) => write!(f, "Cannot reach the server: {reason}"),
            ApiError::Rejected(message) => f.write_str(message),
            ApiError::Server(message) => write!(f, "The server could not answer: {message}"),
        }
    }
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

    fn health(&self) -> BoxFuture<'_, Result<HealthResponse, String>> {
        Box::pin(async move {
            let response = self
                .http
                .get(format!("{}/health", self.base_url))
                .timeout(TIMEOUT)
                .send()
                .await
                .map_err(|error| error.to_string())?
                .error_for_status()
                .map_err(|error| error.to_string())?;
            response.json().await.map_err(|error| error.to_string())
        })
    }

    fn sign_in(&self, request: SignInRequest) -> BoxFuture<'_, Result<SignInResponse, ApiError>> {
        Box::pin(async move {
            let request = self
                .http
                .post(format!("{}/v1/sign-in", self.base_url))
                .json(&request);
            send(request).await
        })
    }

    fn me(&self, token: String) -> BoxFuture<'_, Result<Member, ApiError>> {
        Box::pin(async move {
            let request = self
                .http
                .get(format!("{}/v1/me", self.base_url))
                .bearer_auth(token);
            send(request).await
        })
    }

    fn send(
        &self,
        method: HttpMethod,
        path: String,
        token: String,
        body: Option<String>,
    ) -> BoxFuture<'_, Result<(u16, String), ApiError>> {
        Box::pin(async move {
            let url = format!("{}{path}", self.base_url);
            let mut request = match method {
                HttpMethod::Get => self.http.get(url),
                HttpMethod::Post => self.http.post(url),
                HttpMethod::Put => self.http.put(url),
                HttpMethod::Delete => self.http.delete(url),
            }
            .bearer_auth(token)
            .timeout(TIMEOUT);
            if let Some(body) = body {
                request = request
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(body);
            }
            let unreachable = |error: reqwest::Error| ApiError::Unreachable(error.to_string());
            let response = request.send().await.map_err(unreachable)?;
            let status = response.status().as_u16();
            let body = response.text().await.map_err(unreachable)?;
            Ok((status, body))
        })
    }
}

async fn send<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<T, ApiError> {
    let unreachable = |error: reqwest::Error| ApiError::Unreachable(error.to_string());
    let response = request.timeout(TIMEOUT).send().await.map_err(unreachable)?;
    let status = response.status().as_u16();
    let body = response.text().await.map_err(unreachable)?;
    parse_response(status, &body)
}

#[cfg(test)]
mod tests {
    use luncher_api::{Member, SignInResponse, fixture};

    use super::*;

    fn parsed<T: serde::de::DeserializeOwned>(name: &str) -> T {
        serde_json::from_str(fixture(name)).unwrap()
    }

    #[test]
    fn a_successful_sign_in_parses_into_the_session() {
        let response = parse_response::<SignInResponse>(200, fixture("sign_in_response.json"));

        assert_eq!(response, Ok(parsed("sign_in_response.json")));
    }

    #[test]
    fn a_successful_me_parses_into_the_member() {
        let response = parse_response::<Member>(200, fixture("me_response.json"));

        assert_eq!(response, Ok(parsed("me_response.json")));
    }

    #[test]
    fn wrong_credentials_parse_into_invalid_credentials() {
        let response =
            parse_response::<SignInResponse>(401, fixture("error_invalid_credentials.json"));

        assert_eq!(response, Err(ApiError::InvalidCredentials));
    }

    #[test]
    fn a_refused_token_parses_into_unauthorized() {
        let response = parse_response::<Member>(401, fixture("error_unauthorized.json"));

        assert_eq!(response, Err(ApiError::Unauthorized));
    }

    #[test]
    fn other_error_bodies_keep_the_server_message() {
        for body in [
            r#"{"code":"internal","message":"the server could not answer"}"#,
            r#"{"code":"rate_limited","message":"the server could not answer"}"#,
        ] {
            let response = parse_response::<Member>(500, body);

            assert_eq!(
                response,
                Err(ApiError::Rejected("the server could not answer".to_owned())),
                "{body}"
            );
        }
    }

    #[test]
    fn a_rejection_shows_only_the_server_message() {
        let response = parse_response::<Member>(409, fixture("error_conflict.json"));

        assert_eq!(
            response.unwrap_err().to_string(),
            "A Restriction with this name already exists."
        );
    }

    #[test]
    fn a_rate_limited_sign_in_says_to_try_again_later() {
        for body in [fixture("error_rate_limited.json"), "Too Many Requests"] {
            let response = parse_response::<SignInResponse>(429, body);

            assert_eq!(
                response.unwrap_err().to_string(),
                "Too many attempts. Try again later.",
                "{body}"
            );
        }
    }

    #[test]
    fn an_error_without_a_json_body_names_the_status() {
        let response = parse_response::<Member>(502, "<html>Bad gateway</html>");

        assert!(
            matches!(&response, Err(ApiError::Server(message)) if message.contains("502")),
            "{response:?}"
        );
    }

    #[test]
    fn a_success_with_an_unexpected_body_is_a_server_error() {
        let response = parse_response::<Member>(200, r#"{"id":"member-1"}"#);

        assert!(matches!(response, Err(ApiError::Server(_))), "{response:?}");
    }
}
