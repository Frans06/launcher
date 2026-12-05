//! The server's request handler, independent of the Workers runtime.

use luncher_api::{HealthResponse, HealthStatus};

use crate::ports::{Clock, IdGen};

/// HTTP method of a [`Request`]. Methods the application does not route are `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    /// URL path without query string, for example `/health`.
    pub path: String,
    /// Value of the `Authorization` header, if present.
    pub authorization: Option<String>,
    /// Request body as text, if present.
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// JSON body, if the response has one.
    pub body: Option<String>,
}

/// Routes requests. Generic over its ports so tests can inject fakes.
pub struct Application<C, I> {
    clock: C,
    #[expect(dead_code, reason = "no route creates records yet")]
    ids: I,
}

impl<C: Clock, I: IdGen> Application<C, I> {
    pub fn new(clock: C, ids: I) -> Self {
        Self { clock, ids }
    }

    pub async fn handle(&self, request: &Request) -> Response {
        match (request.method, request.path.as_str()) {
            (Method::Get, "/health") => self.health(),
            _ => Response {
                status: 404,
                body: None,
            },
        }
    }

    fn health(&self) -> Response {
        let body = HealthResponse {
            status: HealthStatus::Ok,
            server_time_ms: self.clock.now().unix_millis(),
        };
        json(200, &body)
    }
}

fn json(status: u16, body: &impl serde::Serialize) -> Response {
    let body = serde_json::to_string(body).expect("wire types always serialize");
    Response {
        status,
        body: Some(body),
    }
}
