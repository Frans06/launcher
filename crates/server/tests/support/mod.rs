//! Fakes and helpers shared by the server application tests.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use luncher_api::LunchEvent;
use luncher_api::{ErrorBody, ErrorCode, SignInResponse, fixture};
use luncher_core::Timestamp;
use luncher_core::ballot::{Settings, Visit};
use luncher_core::lunch::{Lunch, LunchDate};
use luncher_core::nominations::{Nomination, NominationId};
use luncher_core::places::{Location, Place, PlaceId, Restriction, RestrictionId};
use luncher_server::application::{Application, MapConfig, Method, Ports, Request, Response};
use luncher_server::ports::{
    Account, AccountStore, Clock, IdGen, LunchStore, Notifier, PasswordHasher, PlaceStore,
    SignInLimiter, StoreError,
};

pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;
pub const NOW_MS: i64 = 1_765_000_000_123;
/// Matches `crates/api/fixtures/sign_in_request.json`.
pub const ADA_PASSWORD: &str = "correct horse battery staple";

#[derive(Clone)]
pub struct FakeClock(Rc<Cell<i64>>);

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_unix_millis(self.0.get())
    }
}

/// Hands out `id-1`, `id-2`, ...
#[derive(Clone, Default)]
pub struct SeqIds(Rc<Cell<u32>>);

impl IdGen for SeqIds {
    fn new_id(&self) -> String {
        self.0.set(self.0.get() + 1);
        format!("id-{}", self.0.get())
    }
}

#[derive(Clone, Default)]
pub struct FakeAccounts {
    pub accounts: Rc<RefCell<Vec<Account>>>,
    pub failing: Rc<Cell<bool>>,
}

impl AccountStore for FakeAccounts {
    async fn find_by_email(&self, email: &str) -> Result<Option<Account>, StoreError> {
        self.find(|account| account.email == email)
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Account>, StoreError> {
        self.find(|account| account.id == id)
    }

    async fn list_accounts(&self) -> Result<Vec<Account>, StoreError> {
        if self.failing.get() {
            return Err(StoreError("store down".to_owned()));
        }
        Ok(self.accounts.borrow().clone())
    }
}

impl FakeAccounts {
    pub fn find(&self, matches: impl Fn(&Account) -> bool) -> Result<Option<Account>, StoreError> {
        if self.failing.get() {
            return Err(StoreError("store down".to_owned()));
        }
        Ok(self.accounts.borrow().iter().find(|a| matches(a)).cloned())
    }
}

/// Stores passwords as `plain:<password>`.
/// Counts the `verify_nothing` calls it gets.
#[derive(Clone, Default)]
pub struct PlainHasher {
    pub verify_nothing_calls: Rc<Cell<u32>>,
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

/// In-memory [`PlaceStore`]. `failing` makes every call fail.
#[derive(Clone, Default)]
pub struct FakePlaces {
    pub restrictions: Rc<RefCell<Vec<Restriction>>>,
    pub member_restrictions: Rc<RefCell<Vec<(String, Vec<RestrictionId>)>>>,
    pub places: Rc<RefCell<Vec<Place>>>,
    pub nominations: Rc<RefCell<Vec<Nomination>>>,
    pub office: Rc<Cell<Option<Location>>>,
    pub failing: Rc<Cell<bool>>,
}

impl FakePlaces {
    fn check(&self) -> Result<(), StoreError> {
        if self.failing.get() {
            Err(StoreError("store down".to_owned()))
        } else {
            Ok(())
        }
    }
}

impl PlaceStore for FakePlaces {
    async fn office_location(&self) -> Result<Option<Location>, StoreError> {
        self.check()?;
        Ok(self.office.get())
    }

    async fn list_open_nominations(&self) -> Result<Vec<Nomination>, StoreError> {
        self.check()?;
        Ok(self
            .nominations
            .borrow()
            .iter()
            .filter(|nomination| nomination.is_open())
            .cloned()
            .collect())
    }

    async fn add_nomination(&self, nomination: &Nomination) -> Result<bool, StoreError> {
        self.check()?;
        let mut nominations = self.nominations.borrow_mut();
        let taken = nominations.iter().any(|other| {
            other.is_open()
                && other.place_id() == nomination.place_id()
                && other.nominator_id() == nomination.nominator_id()
        });
        if !taken {
            nominations.push(nomination.clone());
        }
        Ok(!taken)
    }

    async fn find_nomination(&self, id: &NominationId) -> Result<Option<Nomination>, StoreError> {
        self.check()?;
        Ok(self
            .nominations
            .borrow()
            .iter()
            .find(|nomination| nomination.id() == id)
            .cloned())
    }

    async fn save_nomination(&self, nomination: &Nomination) -> Result<(), StoreError> {
        self.check()?;
        let mut nominations = self.nominations.borrow_mut();
        nominations.retain(|other| other.id() != nomination.id());
        nominations.push(nomination.clone());
        Ok(())
    }

    async fn list_restrictions(&self) -> Result<Vec<Restriction>, StoreError> {
        self.check()?;
        Ok(self.restrictions.borrow().clone())
    }

    async fn add_restriction(&self, restriction: &Restriction) -> Result<bool, StoreError> {
        self.check()?;
        let mut restrictions = self.restrictions.borrow_mut();
        let taken = restrictions
            .iter()
            .any(|r| r.name().to_lowercase() == restriction.name().to_lowercase());
        if !taken {
            restrictions.push(restriction.clone());
        }
        Ok(!taken)
    }

    async fn member_restrictions(&self, member_id: &str) -> Result<Vec<RestrictionId>, StoreError> {
        self.check()?;
        Ok(self
            .member_restrictions
            .borrow()
            .iter()
            .find(|(id, _)| id == member_id)
            .map(|(_, ids)| ids.clone())
            .unwrap_or_default())
    }

    async fn set_member_restrictions(
        &self,
        member_id: &str,
        restriction_ids: &[RestrictionId],
    ) -> Result<(), StoreError> {
        self.check()?;
        let mut all = self.member_restrictions.borrow_mut();
        all.retain(|(id, _)| id != member_id);
        all.push((member_id.to_owned(), restriction_ids.to_vec()));
        Ok(())
    }

    async fn list_places(&self) -> Result<Vec<Place>, StoreError> {
        self.check()?;
        Ok(self.places.borrow().clone())
    }

    async fn find_place(&self, id: &PlaceId) -> Result<Option<Place>, StoreError> {
        self.check()?;
        Ok(self.places.borrow().iter().find(|p| p.id() == id).cloned())
    }

    async fn save_place(&self, place: &Place) -> Result<(), StoreError> {
        self.check()?;
        let mut places = self.places.borrow_mut();
        places.retain(|p| p.id() != place.id());
        places.push(place.clone());
        Ok(())
    }
}

/// In-memory [`LunchStore`]. `failing` makes every call fail.
#[derive(Clone, Default)]
pub struct FakeLunches {
    pub lunches: Rc<RefCell<Vec<Lunch>>>,
    pub failing: Rc<Cell<bool>>,
    /// Makes `find_lunch` answer `None`, as if another writer stored the Lunch after the read.
    pub hidden_on_read: Rc<Cell<bool>>,
    pub visits: Rc<RefCell<Vec<Visit>>>,
    pub settings: Rc<Cell<Settings>>,
    /// Shared with [`FakePlaces::nominations`] in a [`World`].
    pub nominations: Rc<RefCell<Vec<Nomination>>>,
}

impl FakeLunches {
    fn check(&self) -> Result<(), StoreError> {
        if self.failing.get() {
            Err(StoreError("store down".to_owned()))
        } else {
            Ok(())
        }
    }
}

impl LunchStore for FakeLunches {
    async fn list_visits(&self) -> Result<Vec<Visit>, StoreError> {
        self.check()?;
        Ok(self.visits.borrow().clone())
    }

    async fn settings(&self) -> Result<Settings, StoreError> {
        self.check()?;
        Ok(self.settings.get())
    }

    async fn find_lunch(&self, date: &LunchDate) -> Result<Option<Lunch>, StoreError> {
        self.check()?;
        if self.hidden_on_read.get() {
            return Ok(None);
        }
        Ok(self
            .lunches
            .borrow()
            .iter()
            .find(|lunch| lunch.date() == date)
            .cloned())
    }

    async fn insert_lunch(&self, lunch: &Lunch) -> Result<bool, StoreError> {
        self.check()?;
        let mut lunches = self.lunches.borrow_mut();
        if lunches.iter().any(|other| other.date() == lunch.date()) {
            return Ok(false);
        }
        lunches.push(lunch.clone());
        Ok(true)
    }

    async fn record_result(
        &self,
        lunch: &Lunch,
        won: &[NominationId],
        visit: Option<&Visit>,
    ) -> Result<(), StoreError> {
        self.check()?;
        self.update_lunch(lunch).await?;
        for nomination in self.nominations.borrow_mut().iter_mut() {
            if won.contains(nomination.id()) {
                *nomination = nomination.win().expect("only open Nominations win");
            }
        }
        self.visits.borrow_mut().extend(visit.cloned());
        Ok(())
    }

    async fn update_lunch(&self, lunch: &Lunch) -> Result<(), StoreError> {
        self.check()?;
        let mut lunches = self.lunches.borrow_mut();
        lunches.retain(|other| other.date() != lunch.date());
        lunches.push(lunch.clone());
        Ok(())
    }
}

/// Records each sign-in attempt it is asked about. `refusing` refuses every attempt.
#[derive(Clone, Default)]
pub struct FakeSignInLimiter {
    pub attempts: Rc<RefCell<Vec<(Option<String>, String)>>>,
    pub refusing: Rc<Cell<bool>>,
}

impl SignInLimiter for FakeSignInLimiter {
    async fn allow(&self, client: Option<&str>, email: &str) -> bool {
        self.attempts
            .borrow_mut()
            .push((client.map(str::to_owned), email.to_owned()));
        !self.refusing.get()
    }
}

/// Records every event it is asked to send.
#[derive(Clone, Default)]
pub struct RecordingNotifier {
    pub events: Rc<RefCell<Vec<LunchEvent>>>,
}

impl Notifier for RecordingNotifier {
    async fn notify(&self, event: &LunchEvent) {
        self.events.borrow_mut().push(event.clone());
    }
}

pub type App = Application<
    FakeClock,
    SeqIds,
    FakeAccounts,
    PlainHasher,
    FakePlaces,
    FakeLunches,
    RecordingNotifier,
    FakeSignInLimiter,
>;

pub struct World {
    pub app: App,
    pub now: Rc<Cell<i64>>,
    pub accounts: FakeAccounts,
    pub places: FakePlaces,
    pub lunches: FakeLunches,
    pub notifier: RecordingNotifier,
    pub passwords: PlainHasher,
    pub sign_in_limiter: FakeSignInLimiter,
}

impl World {
    pub fn at(millis: i64) -> Self {
        Self::with_key(millis, b"a test session key, 32 bytes or more".to_vec())
    }

    pub fn with_key(millis: i64, session_key: Vec<u8>) -> Self {
        Self::build(millis, session_key, MapConfig::default())
    }

    /// Ada with an account, and the server holding `map`.
    pub fn with_ada_and_map(map: MapConfig) -> Self {
        let world = Self::build(
            NOW_MS,
            b"a test session key, 32 bytes or more".to_vec(),
            map,
        );
        world.accounts.accounts.borrow_mut().push(ada());
        world
    }

    fn build(millis: i64, session_key: Vec<u8>, map: MapConfig) -> Self {
        let now = Rc::new(Cell::new(millis));
        let accounts = FakeAccounts::default();
        let passwords = PlainHasher::default();
        let places = FakePlaces::default();
        let lunches = FakeLunches {
            nominations: places.nominations.clone(),
            ..FakeLunches::default()
        };
        let notifier = RecordingNotifier::default();
        let sign_in_limiter = FakeSignInLimiter::default();
        let app = Application::new(Ports {
            clock: FakeClock(now.clone()),
            ids: SeqIds::default(),
            accounts: accounts.clone(),
            places: places.clone(),
            lunches: lunches.clone(),
            notifier: notifier.clone(),
            passwords: passwords.clone(),
            sign_in_limiter: sign_in_limiter.clone(),
            session_key,
            map,
        });
        Self {
            app,
            now,
            accounts,
            passwords,
            places,
            lunches,
            notifier,
            sign_in_limiter,
        }
    }

    pub fn with_ada() -> Self {
        let world = Self::at(NOW_MS);
        world.accounts.accounts.borrow_mut().push(ada());
        world
    }

    pub fn send(&self, request: Request) -> Response {
        pollster::block_on(self.app.handle(&request))
    }

    pub fn sign_in(&self, body: &str) -> Response {
        self.send(Request {
            method: Method::Post,
            path: "/v1/sign-in".to_owned(),
            query: None,
            client: None,
            authorization: None,
            body: Some(body.to_owned()),
        })
    }

    pub fn sign_in_from(&self, client: &str, body: &str) -> Response {
        self.send(Request {
            client: Some(client.to_owned()),
            ..request_with_body(Method::Post, "/v1/sign-in", body)
        })
    }

    pub fn me(&self, authorization: Option<&str>) -> Response {
        self.send(Request {
            method: Method::Get,
            path: "/v1/me".to_owned(),
            query: None,
            client: None,
            authorization: authorization.map(str::to_owned),
            body: None,
        })
    }

    pub fn me_with_token(&self, token: &str) -> Response {
        self.me(Some(&format!("Bearer {token}")))
    }

    /// Ada and Bob, both with accounts.
    pub fn with_ada_and_bob() -> Self {
        let world = Self::with_ada();
        world.accounts.accounts.borrow_mut().push(Account {
            id: "member-2".to_owned(),
            name: "Bob".to_owned(),
            email: "bob@example.test".to_owned(),
            password_hash: "plain:bob's password".to_owned(),
            password_changed_at: Timestamp::from_unix_millis(NOW_MS - 30 * DAY_MS),
        });
        world
    }

    /// A session token for Bob; needs [`World::with_ada_and_bob`].
    pub fn bob_token(&self) -> String {
        let response = self.sign_in(r#"{"email":"bob@example.test","password":"bob's password"}"#);
        assert_eq!(response.status, 200, "sign-in failed: {:?}", response.body);
        parse::<SignInResponse>(&response).token
    }

    /// A session token for Ada.
    pub fn ada_token(&self) -> String {
        self.sign_in_as_ada().token
    }

    /// `method path` with `Authorization: Bearer token` and an optional JSON body.
    /// `path` may end in `?query`.
    pub fn call(&self, method: Method, path: &str, token: &str, body: Option<&str>) -> Response {
        let (path, query) = match path.split_once('?') {
            Some((path, query)) => (path, Some(query.to_owned())),
            None => (path, None),
        };
        self.send(Request {
            method,
            path: path.to_owned(),
            query,
            client: None,
            authorization: Some(format!("Bearer {token}")),
            body: body.map(str::to_owned),
        })
    }

    pub fn sign_in_as_ada(&self) -> SignInResponse {
        let response = self.sign_in(fixture("sign_in_request.json"));
        assert_eq!(response.status, 200, "sign-in failed: {:?}", response.body);
        parse(&response)
    }
}

pub fn ada() -> Account {
    Account {
        id: "member-1".to_owned(),
        name: "Ada".to_owned(),
        email: "ada@example.test".to_owned(),
        password_hash: format!("plain:{ADA_PASSWORD}"),
        password_changed_at: Timestamp::from_unix_millis(NOW_MS - 30 * DAY_MS),
    }
}

pub fn request_with_body(method: Method, path: &str, body: &str) -> Request {
    Request {
        body: Some(body.to_owned()),
        ..request(method, path)
    }
}

pub fn request(method: Method, path: &str) -> Request {
    Request {
        method,
        path: path.to_owned(),
        query: None,
        client: None,
        authorization: None,
        body: None,
    }
}

pub fn parse_fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
    serde_json::from_str(fixture(name)).unwrap()
}

pub fn parse<T: serde::de::DeserializeOwned>(response: &Response) -> T {
    serde_json::from_str(response.body.as_deref().expect("body")).unwrap()
}

pub fn error_code(response: &Response) -> ErrorCode {
    parse::<ErrorBody>(response).code
}

pub fn assert_unauthorized(response: &Response) {
    assert_eq!(response.status, 401);
    assert_eq!(
        parse::<ErrorBody>(response),
        parse_fixture("error_unauthorized.json")
    );
}
