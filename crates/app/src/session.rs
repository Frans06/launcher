//! The member's session: kept in the OS keychain, so a member signs in once per laptop.

use luncher_api::{Member, SignInRequest};
use luncher_core::Timestamp;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

use crate::api_client::{ApiClient, ApiError};

/// What the keychain holds for a signed-in member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredSession {
    pub token: String,
    pub expires_at_ms: i64,
    pub member: Member,
}

/// One keychain entry holding a [`StoredSession`]. Errors carry a human-readable reason.
pub trait SessionStore {
    /// The stored session, `None` when there is none.
    fn load(&self) -> Result<Option<StoredSession>, String>;
    fn save(&self, session: &StoredSession) -> Result<(), String>;
    /// Removes the stored session. Clearing an empty store succeeds.
    fn clear(&self) -> Result<(), String>;
}

/// The [`SessionStore`] the app registers in Tauri managed state.
pub type SharedSessionStore = Box<dyn SessionStore + Send + Sync>;

/// A [`SessionStore`] that keeps the last answer of `inner` in memory, so the keychain is
/// read once per run. A failed read is not kept; a failed write leaves the memory as it was.
pub struct CachedSessionStore<S> {
    inner: S,
    cached: Mutex<Option<Option<StoredSession>>>,
}

impl<S: SessionStore> CachedSessionStore<S> {
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            cached: Mutex::new(None),
        }
    }

    #[cfg(test)]
    pub fn inner(&self) -> &S {
        &self.inner
    }

    fn cached(&self) -> std::sync::MutexGuard<'_, Option<Option<StoredSession>>> {
        self.cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl<S: SessionStore> SessionStore for CachedSessionStore<S> {
    fn load(&self) -> Result<Option<StoredSession>, String> {
        let mut cached = self.cached();
        if let Some(session) = cached.as_ref() {
            return Ok(session.clone());
        }
        let session = self.inner.load()?;
        *cached = Some(session.clone());
        Ok(session)
    }

    fn save(&self, session: &StoredSession) -> Result<(), String> {
        let mut cached = self.cached();
        self.inner.save(session)?;
        *cached = Some(Some(session.clone()));
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        let mut cached = self.cached();
        self.inner.clear()?;
        *cached = Some(None);
        Ok(())
    }
}

/// [`SessionStore`] in the OS keychain (macOS Keychain, Windows Credential Manager, Secret
/// Service on Linux), as one entry holding the session as JSON.
pub struct KeychainSessionStore;

const KEYCHAIN_SERVICE: &str = "com.gadventures.luncher";
const KEYCHAIN_ACCOUNT: &str = "session";

impl KeychainSessionStore {
    fn entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(|error| error.to_string())
    }
}

impl SessionStore for KeychainSessionStore {
    fn load(&self) -> Result<Option<StoredSession>, String> {
        match Self::entry()?.get_password() {
            Ok(json) => serde_json::from_str(&json)
                .map(Some)
                .map_err(|error| format!("the stored session is unreadable: {error}")),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save(&self, session: &StoredSession) -> Result<(), String> {
        let json = serde_json::to_string(session).expect("a session always serializes");
        Self::entry()?
            .set_password(&json)
            .map_err(|error| error.to_string())
    }

    fn clear(&self) -> Result<(), String> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

/// What the window shows: the sign-in screen, or the app for `member`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SessionState {
    SignedOut,
    SignedIn { member: Member },
}

/// The session at app start. A stored session that expired or that the server refuses is
/// forgotten. When the server cannot answer, the stored session stands until it can.
pub async fn restore(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    now: Timestamp,
) -> SessionState {
    let stored = match store.load() {
        Ok(Some(stored)) => stored,
        Ok(None) => return SessionState::SignedOut,
        Err(error) => {
            eprintln!("luncher: cannot read the session from the keychain: {error}");
            return SessionState::SignedOut;
        }
    };
    if now.unix_millis() >= stored.expires_at_ms {
        forget(store);
        return SessionState::SignedOut;
    }
    match client.me(stored.token.clone()).await {
        Ok(member) => {
            if member != stored.member {
                let refreshed = StoredSession {
                    member: member.clone(),
                    ..stored
                };
                if let Err(error) = store.save(&refreshed) {
                    eprintln!("luncher: cannot update the session in the keychain: {error}");
                }
            }
            SessionState::SignedIn { member }
        }
        Err(ApiError::Unauthorized) => {
            forget(store);
            SessionState::SignedOut
        }
        Err(_) => SessionState::SignedIn {
            member: stored.member,
        },
    }
}

fn forget(store: &(impl SessionStore + ?Sized)) {
    if let Err(error) = store.clear() {
        eprintln!("luncher: cannot remove the session from the keychain: {error}");
    }
}

/// Signs in, keeps the session in `store` and returns the signed-in state, or a message
/// for the sign-in screen.
pub async fn sign_in(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    email: &str,
    password: &str,
) -> Result<SessionState, String> {
    let request = SignInRequest {
        email: email.to_owned(),
        password: password.to_owned(),
    };
    let response = client
        .sign_in(request)
        .await
        .map_err(|error| error.to_string())?;
    let session = StoredSession {
        token: response.token,
        expires_at_ms: response.expires_at_ms,
        member: response.member,
    };
    store
        .save(&session)
        .map_err(|error| format!("Signed in, but the keychain cannot keep the session: {error}"))?;
    Ok(SessionState::SignedIn {
        member: session.member,
    })
}

/// Forgets the session on this laptop. The token stays valid on the server until it
/// expires.
pub fn sign_out(store: &(impl SessionStore + ?Sized)) -> Result<SessionState, String> {
    store
        .clear()
        .map_err(|error| format!("The keychain cannot remove the session: {error}"))?;
    Ok(SessionState::SignedOut)
}

#[cfg(test)]
mod tests {
    use luncher_api::{SignInResponse, fixture};

    use super::*;
    use crate::fakes::{FakeApiClient, FakeSessionStore};

    const NOW_MS: i64 = 1_765_000_000_123;

    fn now() -> Timestamp {
        Timestamp::from_unix_millis(NOW_MS)
    }

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    fn ada() -> Member {
        serde_json::from_str(fixture("me_response.json")).unwrap()
    }

    fn signed_in_response() -> SignInResponse {
        serde_json::from_str(fixture("sign_in_response.json")).unwrap()
    }

    fn stored(expires_at_ms: i64) -> StoredSession {
        StoredSession {
            token: "stored-token".to_owned(),
            expires_at_ms,
            member: ada(),
        }
    }

    fn signed_in(member: Member) -> SessionState {
        SessionState::SignedIn { member }
    }

    #[test]
    fn without_a_stored_session_the_app_starts_signed_out() {
        let store = FakeSessionStore::default();
        let client = FakeApiClient::default();

        assert_eq!(
            block_on(restore(&store, &client, now())),
            SessionState::SignedOut
        );
        assert_eq!(client.calls(), Vec::<String>::new());
    }

    #[test]
    fn a_stored_session_the_server_accepts_restores_with_the_current_member() {
        let store = FakeSessionStore::holding(stored(NOW_MS + 1));
        let renamed = Member {
            name: "Ada L.".to_owned(),
            ..ada()
        };
        let client = FakeApiClient {
            me: Ok(renamed.clone()),
            ..FakeApiClient::default()
        };

        let state = block_on(restore(&store, &client, now()));

        assert_eq!(state, signed_in(renamed.clone()));
        assert_eq!(client.calls(), ["me stored-token"]);
        assert_eq!(store.stored().unwrap().member, renamed);
    }

    #[test]
    fn a_stored_session_the_server_refuses_is_forgotten() {
        let store = FakeSessionStore::holding(stored(NOW_MS + 1));
        let client = FakeApiClient {
            me: Err(ApiError::Unauthorized),
            ..FakeApiClient::default()
        };

        assert_eq!(
            block_on(restore(&store, &client, now())),
            SessionState::SignedOut
        );
        assert_eq!(store.stored(), None);
    }

    #[test]
    fn a_stored_session_survives_an_unreachable_server() {
        for error in [
            ApiError::Unreachable("connection refused".to_owned()),
            ApiError::Server("HTTP 502".to_owned()),
        ] {
            let store = FakeSessionStore::holding(stored(NOW_MS + 1));
            let client = FakeApiClient {
                me: Err(error),
                ..FakeApiClient::default()
            };

            assert_eq!(block_on(restore(&store, &client, now())), signed_in(ada()));
            assert_eq!(store.stored(), Some(stored(NOW_MS + 1)));
        }
    }

    #[test]
    fn an_expired_stored_session_is_forgotten_without_asking_the_server() {
        let store = FakeSessionStore::holding(stored(NOW_MS));
        let client = FakeApiClient {
            me: Ok(ada()),
            ..FakeApiClient::default()
        };

        assert_eq!(
            block_on(restore(&store, &client, now())),
            SessionState::SignedOut
        );
        assert_eq!(store.stored(), None);
        assert_eq!(client.calls(), Vec::<String>::new());
    }

    #[test]
    fn an_unreadable_keychain_starts_signed_out() {
        let store = FakeSessionStore {
            failing: true,
            ..FakeSessionStore::default()
        };

        let state = block_on(restore(&store, &FakeApiClient::default(), now()));

        assert_eq!(state, SessionState::SignedOut);
    }

    #[test]
    fn signing_in_keeps_the_session_in_the_keychain() {
        let store = FakeSessionStore::default();
        let client = FakeApiClient {
            sign_in: Ok(signed_in_response()),
            ..FakeApiClient::default()
        };

        let state = block_on(sign_in(&store, &client, "ada@example.test", "secret"));

        let response = signed_in_response();
        assert_eq!(state, Ok(signed_in(response.member.clone())));
        assert_eq!(client.calls(), ["sign_in ada@example.test secret"]);
        assert_eq!(
            store.stored(),
            Some(StoredSession {
                token: response.token,
                expires_at_ms: response.expires_at_ms,
                member: response.member,
            })
        );
    }

    #[test]
    fn a_refused_sign_in_keeps_nothing_and_says_why() {
        let store = FakeSessionStore::default();
        let client = FakeApiClient {
            sign_in: Err(ApiError::InvalidCredentials),
            ..FakeApiClient::default()
        };

        let state = block_on(sign_in(&store, &client, "ada@example.test", "wrong"));

        assert_eq!(state, Err("Email or password is wrong.".to_owned()));
        assert_eq!(store.stored(), None);
    }

    #[test]
    fn a_sign_in_the_keychain_cannot_keep_is_an_error() {
        let store = FakeSessionStore {
            failing: true,
            ..FakeSessionStore::default()
        };
        let client = FakeApiClient {
            sign_in: Ok(signed_in_response()),
            ..FakeApiClient::default()
        };

        let state = block_on(sign_in(&store, &client, "ada@example.test", "secret"));

        assert!(
            matches!(&state, Err(message) if message.contains("keychain is locked")),
            "{state:?}"
        );
    }

    #[test]
    fn signing_out_forgets_the_session() {
        let store = FakeSessionStore::holding(stored(NOW_MS + 1));

        assert_eq!(sign_out(&store), Ok(SessionState::SignedOut));
        assert_eq!(store.stored(), None);
    }

    #[test]
    fn a_sign_out_the_keychain_refuses_is_an_error() {
        let store = FakeSessionStore {
            failing: true,
            ..FakeSessionStore::default()
        };

        assert!(sign_out(&store).is_err());
    }

    #[test]
    fn the_window_receives_the_state_tagged_by_status() {
        assert_eq!(
            serde_json::to_value(SessionState::SignedOut).unwrap(),
            serde_json::json!({"status": "signed_out"})
        );
        assert_eq!(
            serde_json::to_value(signed_in(ada())).unwrap(),
            serde_json::json!({
                "status": "signed_in",
                "member": {"id": "member-1", "name": "Ada", "email": "ada@example.test"}
            })
        );
    }

    #[test]
    fn the_cached_store_reads_the_keychain_once() {
        let store = CachedSessionStore::new(FakeSessionStore::holding(stored(NOW_MS + 1)));

        assert_eq!(store.load(), Ok(Some(stored(NOW_MS + 1))));
        assert_eq!(store.load(), Ok(Some(stored(NOW_MS + 1))));

        assert_eq!(*store.inner().loads.lock().unwrap(), 1);
    }

    #[test]
    fn the_cached_store_answers_with_what_it_saved_and_cleared() {
        let store = CachedSessionStore::new(FakeSessionStore::default());

        store.save(&stored(NOW_MS + 1)).unwrap();
        assert_eq!(store.load(), Ok(Some(stored(NOW_MS + 1))));
        assert_eq!(store.inner().stored(), Some(stored(NOW_MS + 1)));

        store.clear().unwrap();
        assert_eq!(store.load(), Ok(None));
        assert_eq!(store.inner().stored(), None);
        assert_eq!(*store.inner().loads.lock().unwrap(), 0);
    }

    #[test]
    fn the_cached_store_reads_again_after_a_failed_read() {
        let store = CachedSessionStore::new(FakeSessionStore {
            failing: true,
            ..FakeSessionStore::default()
        });

        assert!(store.load().is_err());
        assert!(store.load().is_err());

        assert_eq!(*store.inner().loads.lock().unwrap(), 2);
    }

    #[test]
    fn the_cached_store_keeps_its_answer_when_a_write_fails() {
        let store = CachedSessionStore::new(FakeSessionStore {
            failing_writes: true,
            ..FakeSessionStore::holding(stored(NOW_MS + 1))
        });
        store.load().unwrap();

        assert!(store.save(&stored(NOW_MS + 2)).is_err());
        assert!(store.clear().is_err());

        assert_eq!(store.load(), Ok(Some(stored(NOW_MS + 1))));
    }
}
