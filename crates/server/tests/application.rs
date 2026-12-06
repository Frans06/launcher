use std::cell::{Cell, RefCell};
use std::rc::Rc;

use luncher_api::{
    ErrorBody, ErrorCode, HealthResponse, HealthStatus, Member, SignInResponse, fixture,
};
use luncher_core::Timestamp;
use luncher_server::application::{Application, Method, Ports, Request, Response};
use luncher_server::ports::{Account, AccountStore, Clock, IdGen, PasswordHasher, StoreError};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const NOW_MS: i64 = 1_765_000_000_123;
/// Matches `crates/api/fixtures/sign_in_request.json`.
const ADA_PASSWORD: &str = "correct horse battery staple";

#[derive(Clone)]
struct FakeClock(Rc<Cell<i64>>);

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_unix_millis(self.0.get())
    }
}

struct FixedId;

impl IdGen for FixedId {
    fn new_id(&self) -> String {
        "id-1".to_owned()
    }
}

#[derive(Clone, Default)]
struct FakeAccounts {
    accounts: Rc<RefCell<Vec<Account>>>,
    failing: Rc<Cell<bool>>,
}

impl AccountStore for FakeAccounts {
    async fn find_by_email(&self, email: &str) -> Result<Option<Account>, StoreError> {
        self.find(|account| account.email == email)
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Account>, StoreError> {
        self.find(|account| account.id == id)
    }
}

impl FakeAccounts {
    fn find(&self, matches: impl Fn(&Account) -> bool) -> Result<Option<Account>, StoreError> {
        if self.failing.get() {
            return Err(StoreError("store down".to_owned()));
        }
        Ok(self.accounts.borrow().iter().find(|a| matches(a)).cloned())
    }
}

/// Stores passwords as `plain:<password>`.
/// Counts the `verify_nothing` calls it gets.
#[derive(Clone, Default)]
struct PlainHasher {
    verify_nothing_calls: Rc<Cell<u32>>,
}

impl PasswordHasher for PlainHasher {
    fn verify(&self, password: &str, hash: &str) -> bool {
        hash.strip_prefix("plain:") == Some(password)
    }

    fn verify_nothing(&self, _password: &str) {
        self.verify_nothing_calls
            .set(self.verify_nothing_calls.get() + 1);
    }
}

type App = Application<FakeClock, FixedId, FakeAccounts, PlainHasher>;

struct World {
    app: App,
    now: Rc<Cell<i64>>,
    accounts: FakeAccounts,
    passwords: PlainHasher,
}

impl World {
    fn at(millis: i64) -> Self {
        Self::with_key(millis, b"a test session key, 32 bytes or more".to_vec())
    }

    fn with_key(millis: i64, session_key: Vec<u8>) -> Self {
        let now = Rc::new(Cell::new(millis));
        let accounts = FakeAccounts::default();
        let passwords = PlainHasher::default();
        let app = Application::new(Ports {
            clock: FakeClock(now.clone()),
            ids: FixedId,
            accounts: accounts.clone(),
            passwords: passwords.clone(),
            session_key,
        });
        Self {
            app,
            now,
            accounts,
            passwords,
        }
    }

    fn with_ada() -> Self {
        let world = Self::at(NOW_MS);
        world.accounts.accounts.borrow_mut().push(ada());
        world
    }

    fn send(&self, request: Request) -> Response {
        pollster::block_on(self.app.handle(&request))
    }

    fn sign_in(&self, body: &str) -> Response {
        self.send(Request {
            method: Method::Post,
            path: "/v1/sign-in".to_owned(),
            authorization: None,
            body: Some(body.to_owned()),
        })
    }

    fn me(&self, authorization: Option<&str>) -> Response {
        self.send(Request {
            method: Method::Get,
            path: "/v1/me".to_owned(),
            authorization: authorization.map(str::to_owned),
            body: None,
        })
    }

    fn me_with_token(&self, token: &str) -> Response {
        self.me(Some(&format!("Bearer {token}")))
    }

    fn sign_in_as_ada(&self) -> SignInResponse {
        let response = self.sign_in(fixture("sign_in_request.json"));
        assert_eq!(response.status, 200, "sign-in failed: {:?}", response.body);
        parse(&response)
    }
}

fn ada() -> Account {
    Account {
        id: "member-1".to_owned(),
        name: "Ada".to_owned(),
        email: "ada@example.test".to_owned(),
        password_hash: format!("plain:{ADA_PASSWORD}"),
        password_changed_at: Timestamp::from_unix_millis(NOW_MS - 30 * DAY_MS),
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

fn parse_fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
    serde_json::from_str(fixture(name)).unwrap()
}

fn parse<T: serde::de::DeserializeOwned>(response: &Response) -> T {
    serde_json::from_str(response.body.as_deref().expect("body")).unwrap()
}

#[test]
fn health_answers_ok_with_the_injected_clock_time() {
    let response = World::at(NOW_MS).send(request(Method::Get, "/health"));

    assert_eq!(response.status, 200);
    let body: HealthResponse = parse(&response);
    assert_eq!(
        body,
        HealthResponse {
            status: HealthStatus::Ok,
            server_time_ms: NOW_MS
        }
    );
}

#[test]
fn unknown_path_is_not_found() {
    let response = World::at(0).send(request(Method::Get, "/nope"));

    assert_eq!(response.status, 404);
    assert_eq!(response.body, None);
}

#[test]
fn health_refuses_other_methods_as_not_found() {
    let response = World::at(0).send(request(Method::Other, "/health"));

    assert_eq!(response.status, 404);
}

#[test]
fn sign_in_with_correct_credentials_returns_a_90_day_session() {
    let body = World::with_ada().sign_in_as_ada();
    let shape: SignInResponse = parse_fixture("sign_in_response.json");

    assert_eq!(body.member, shape.member);
    assert_eq!(body.member, parse_fixture::<Member>("me_response.json"));
    assert_eq!(body.expires_at_ms, NOW_MS + 90 * DAY_MS);
    assert!(!body.token.is_empty());
}

fn error_code(response: &Response) -> ErrorCode {
    parse::<ErrorBody>(response).code
}

#[test]
fn sign_in_with_a_wrong_password_is_refused_as_invalid_credentials() {
    let response = World::with_ada().sign_in(r#"{"email":"ada@example.test","password":"wrong"}"#);

    assert_eq!(response.status, 401);
    assert_eq!(
        parse::<ErrorBody>(&response),
        parse_fixture("error_invalid_credentials.json")
    );
}

#[test]
fn sign_in_with_an_unknown_email_answers_like_a_wrong_password() {
    let world = World::with_ada();
    let unknown = world.sign_in(&format!(
        r#"{{"email":"bob@example.test","password":"{ADA_PASSWORD}"}}"#
    ));
    let wrong = world.sign_in(r#"{"email":"ada@example.test","password":"wrong"}"#);

    assert_eq!(unknown, wrong);
}

#[test]
fn sign_in_ignores_email_case_and_surrounding_spaces() {
    let response = World::with_ada().sign_in(&format!(
        r#"{{"email":"  Ada@Example.TEST ","password":"{ADA_PASSWORD}"}}"#
    ));

    assert_eq!(response.status, 200);
}

#[test]
fn sign_in_does_not_trim_the_password() {
    let response = World::with_ada().sign_in(&format!(
        r#"{{"email":"ada@example.test","password":" {ADA_PASSWORD}"}}"#
    ));

    assert_eq!(response.status, 401);
}

#[test]
fn sign_in_with_a_malformed_body_is_a_bad_request() {
    let world = World::with_ada();
    for body in ["", "not json", r#"{"email":"ada@example.test"}"#] {
        let response = world.sign_in(body);

        assert_eq!(response.status, 400, "body {body:?}");
        assert_eq!(error_code(&response), ErrorCode::BadRequest);
    }
}

#[test]
fn sign_in_while_the_store_is_down_is_an_internal_error() {
    let world = World::with_ada();
    world.accounts.failing.set(true);

    let response = world.sign_in(fixture("sign_in_request.json"));

    assert_eq!(response.status, 500);
    assert_eq!(error_code(&response), ErrorCode::Internal);
}

fn assert_unauthorized(response: &Response) {
    assert_eq!(response.status, 401);
    assert_eq!(
        parse::<ErrorBody>(response),
        parse_fixture("error_unauthorized.json")
    );
}

#[test]
fn me_with_a_fresh_session_returns_the_signed_in_member() {
    let world = World::with_ada();
    let session = world.sign_in_as_ada();

    let response = world.me_with_token(&session.token);

    assert_eq!(response.status, 200);
    assert_eq!(parse::<Member>(&response), session.member);
}

#[test]
fn me_without_a_bearer_token_is_unauthorized() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    assert_unauthorized(&world.me(None));
    assert_unauthorized(&world.me(Some("")));
    assert_unauthorized(&world.me(Some(&token)));
    assert_unauthorized(&world.me(Some(&format!("Basic {token}"))));
}

#[test]
fn me_with_a_tampered_token_is_unauthorized() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;
    let (payload, signature) = token.split_once('.').unwrap();
    let mut forged_signature = signature.to_owned();
    let last = if forged_signature.ends_with('A') {
        "B"
    } else {
        "A"
    };
    forged_signature.replace_range(forged_signature.len() - 1.., last);

    assert_unauthorized(&world.me_with_token(&format!("{payload}.{forged_signature}")));
    assert_unauthorized(&world.me_with_token(&format!("{payload}x.{signature}")));
    assert_unauthorized(&world.me_with_token("garbage"));
}

#[test]
fn me_with_a_token_signed_by_another_key_is_unauthorized() {
    let world = World::with_ada();
    let (token, _) = luncher_server::session::issue(b"another key", "member-1", NOW_MS);

    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn a_session_works_until_90_days_after_sign_in() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    world.now.set(NOW_MS + 90 * DAY_MS - 1);
    assert_eq!(world.me_with_token(&token).status, 200);

    world.now.set(NOW_MS + 90 * DAY_MS);
    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn a_session_ends_when_its_account_is_removed() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    world.accounts.accounts.borrow_mut().clear();

    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn a_session_ends_when_the_password_is_reset_after_it_was_issued() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;

    world.accounts.accounts.borrow_mut()[0].password_changed_at =
        Timestamp::from_unix_millis(NOW_MS);
    assert_eq!(world.me_with_token(&token).status, 200);

    world.accounts.accounts.borrow_mut()[0].password_changed_at =
        Timestamp::from_unix_millis(NOW_MS + 1);
    assert_unauthorized(&world.me_with_token(&token));
}

#[test]
fn me_while_the_store_is_down_is_an_internal_error() {
    let world = World::with_ada();
    let token = world.sign_in_as_ada().token;
    world.accounts.failing.set(true);

    let response = world.me_with_token(&token);

    assert_eq!(response.status, 500);
    assert_eq!(error_code(&response), ErrorCode::Internal);
}

#[test]
fn no_route_creates_an_account() {
    let world = World::with_ada();
    for (method, path) in [(Method::Post, "/v1/accounts"), (Method::Post, "/v1/me")] {
        let mut request = request(method, path);
        request.body =
            Some(r#"{"name":"Eve","email":"eve@example.test","password":"x"}"#.to_owned());

        assert_eq!(world.send(request).status, 404, "{path}");
    }
}

#[test]
fn health_answers_without_a_valid_session_key() {
    for key in [Vec::new(), vec![b'k'; 31]] {
        let response = World::with_key(NOW_MS, key).send(request(Method::Get, "/health"));

        assert_eq!(response.status, 200);
    }
}

#[test]
fn sign_in_and_me_without_a_valid_session_key_are_internal_errors() {
    for key in [Vec::new(), vec![b'k'; 31]] {
        let world = World::with_key(NOW_MS, key);
        world.accounts.accounts.borrow_mut().push(ada());

        let sign_in = world.sign_in(fixture("sign_in_request.json"));
        let me = world.me_with_token("anything");

        for response in [sign_in, me] {
            assert_eq!(response.status, 500);
            assert_eq!(error_code(&response), ErrorCode::Internal);
        }
    }
}

#[test]
fn a_32_byte_session_key_is_enough() {
    let world = World::with_key(NOW_MS, vec![b'k'; 32]);
    world.accounts.accounts.borrow_mut().push(ada());

    world.sign_in_as_ada();
}

#[test]
fn sign_in_refuses_a_body_over_4_kib() {
    let world = World::with_ada();
    let padded = |len: usize| {
        let prefix = r#"{"email":"ada@example.test","password":""#;
        let suffix = r#""}"#;
        format!(
            "{prefix}{}{suffix}",
            "x".repeat(len - prefix.len() - suffix.len())
        )
    };

    assert_eq!(world.sign_in(&padded(4096)).status, 401);

    let response = world.sign_in(&padded(4097));
    assert_eq!(response.status, 400);
    assert_eq!(error_code(&response), ErrorCode::BadRequest);
}

#[test]
fn sign_in_does_the_dummy_verify_only_for_an_unknown_email() {
    let world = World::with_ada();
    let calls = || world.passwords.verify_nothing_calls.get();

    world.sign_in(r#"{"email":"ada@example.test","password":"wrong"}"#);
    assert_eq!(calls(), 0);

    world.sign_in(r#"{"email":"bob@example.test","password":"wrong"}"#);
    assert_eq!(calls(), 1);
}
