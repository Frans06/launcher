use luncher_api::{HealthResponse, HealthStatus};
use luncher_core::Timestamp;
use luncher_server::application::{Application, Method, Request};
use luncher_server::ports::{Clock, IdGen};

struct FixedClock(Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

struct FixedId;

impl IdGen for FixedId {
    fn new_id(&self) -> String {
        "id-1".to_owned()
    }
}

fn app_at(millis: i64) -> Application<FixedClock, FixedId> {
    Application::new(FixedClock(Timestamp::from_unix_millis(millis)), FixedId)
}

trait HandleBlocking {
    fn handle_blocking(&self, request: &Request) -> luncher_server::application::Response;
}

impl HandleBlocking for Application<FixedClock, FixedId> {
    fn handle_blocking(&self, request: &Request) -> luncher_server::application::Response {
        pollster::block_on(self.handle(request))
    }
}

fn request(method: Method, path: &str) -> Request {
    Request {
        method,
        path: path.to_owned(),
        authorization: None,
        body: None,
    }
}

#[test]
fn health_answers_ok_with_the_injected_clock_time() {
    let response = app_at(1_765_000_000_123).handle_blocking(&request(Method::Get, "/health"));

    assert_eq!(response.status, 200);
    let body: HealthResponse =
        serde_json::from_str(response.body.as_deref().expect("body")).unwrap();
    assert_eq!(
        body,
        HealthResponse {
            status: HealthStatus::Ok,
            server_time_ms: 1_765_000_000_123
        }
    );
}

#[test]
fn unknown_path_is_not_found() {
    let response = app_at(0).handle_blocking(&request(Method::Get, "/nope"));

    assert_eq!(response.status, 404);
    assert_eq!(response.body, None);
}

#[test]
fn health_refuses_other_methods_as_not_found() {
    let response = app_at(0).handle_blocking(&request(Method::Other, "/health"));

    assert_eq!(response.status, 404);
}
