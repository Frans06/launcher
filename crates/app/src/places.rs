//! Places, Nominations, the shared Restriction list, the member's own Restrictions and the
//! map settings, called with the session token from the keychain.

use luncher_api::{
    CreateNominationRequest, CreateRestrictionRequest, MapConfigResponse, MemberRestrictions,
    Nomination, Place, PlaceInput, Restriction,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api_client::{ApiClient, ApiError, HttpMethod, parse_response};
use crate::session::{SessionStore, StoredSession};

/// Why a command failed. `signed_out` means the session is gone: the window shows the
/// sign-in screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    pub signed_out: bool,
    pub message: String,
}

impl CommandError {
    fn signed_out() -> Self {
        Self {
            signed_out: true,
            message: ApiError::Unauthorized.to_string(),
        }
    }

    fn other(message: impl Into<String>) -> Self {
        Self {
            signed_out: false,
            message: message.into(),
        }
    }
}

pub async fn list_restrictions(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
) -> Result<Vec<Restriction>, CommandError> {
    call(
        store,
        client,
        HttpMethod::Get,
        |_| "/v1/restrictions".to_owned(),
        None::<()>,
    )
    .await
}

pub async fn add_restriction(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    name: String,
) -> Result<Restriction, CommandError> {
    let body = CreateRestrictionRequest { name };
    call(
        store,
        client,
        HttpMethod::Post,
        |_| "/v1/restrictions".to_owned(),
        Some(body),
    )
    .await
}

pub async fn my_restrictions(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
) -> Result<MemberRestrictions, CommandError> {
    call(
        store,
        client,
        HttpMethod::Get,
        member_restrictions_path,
        None::<()>,
    )
    .await
}

pub async fn set_my_restrictions(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    restriction_ids: Vec<String>,
) -> Result<MemberRestrictions, CommandError> {
    let body = MemberRestrictions { restriction_ids };
    call(
        store,
        client,
        HttpMethod::Put,
        member_restrictions_path,
        Some(body),
    )
    .await
}

pub async fn list_places(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
) -> Result<Vec<Place>, CommandError> {
    call(
        store,
        client,
        HttpMethod::Get,
        |_| "/v1/places".to_owned(),
        None::<()>,
    )
    .await
}

pub async fn add_place(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    input: PlaceInput,
) -> Result<Place, CommandError> {
    call(
        store,
        client,
        HttpMethod::Post,
        |_| "/v1/places".to_owned(),
        Some(input),
    )
    .await
}

pub async fn edit_place(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    place_id: String,
    input: PlaceInput,
) -> Result<Place, CommandError> {
    let path = |_: &StoredSession| format!("/v1/places/{}", encode_segment(&place_id));
    call(store, client, HttpMethod::Put, path, Some(input)).await
}

pub async fn list_nominations(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
) -> Result<Vec<Nomination>, CommandError> {
    call(
        store,
        client,
        HttpMethod::Get,
        |_| "/v1/nominations".to_owned(),
        None::<()>,
    )
    .await
}

/// Nominates `place_id` as the signed-in member.
pub async fn nominate(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    place_id: String,
) -> Result<Nomination, CommandError> {
    let body = CreateNominationRequest { place_id };
    call(
        store,
        client,
        HttpMethod::Post,
        |_| "/v1/nominations".to_owned(),
        Some(body),
    )
    .await
}

/// Withdraws the signed-in member's Nomination `nomination_id`.
pub async fn withdraw_nomination(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    nomination_id: String,
) -> Result<(), CommandError> {
    let path = |_: &StoredSession| format!("/v1/nominations/{}", encode_segment(&nomination_id));
    call(store, client, HttpMethod::Delete, path, None::<()>).await
}

/// What the map needs: the Google Maps key and map ID (`google: null` when the server has
/// none) and the office location.
pub async fn map_config(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
) -> Result<MapConfigResponse, CommandError> {
    call(
        store,
        client,
        HttpMethod::Get,
        |_| "/v1/map-config".to_owned(),
        None::<()>,
    )
    .await
}

fn member_restrictions_path(session: &StoredSession) -> String {
    format!(
        "/v1/members/{}/restrictions",
        encode_segment(&session.member.id)
    )
}

/// `segment` with every byte outside the URL unreserved set percent-encoded.
pub(crate) fn encode_segment(segment: &str) -> String {
    segment
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Sends `method` to the path `path` builds from the stored session, with its token and
/// `body` as JSON. A missing session or a refused token is a `signed_out` error; a refused
/// token also removes the stored session.
pub(crate) async fn call<T: DeserializeOwned>(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    method: HttpMethod,
    path: impl FnOnce(&StoredSession) -> String,
    body: Option<impl Serialize>,
) -> Result<T, CommandError> {
    let session = match store.load() {
        Ok(Some(session)) => session,
        Ok(None) => return Err(CommandError::signed_out()),
        Err(error) => {
            return Err(CommandError::other(format!(
                "The keychain cannot read the session: {error}"
            )));
        }
    };
    let body = body.map(|body| serde_json::to_string(&body).expect("wire types always serialize"));
    let result = client
        .send(method, path(&session), session.token, body)
        .await
        .and_then(|(status, body)| {
            let body = if status == 204 { "null" } else { body.as_str() };
            parse_response(status, body)
        });
    match result {
        Ok(value) => Ok(value),
        Err(ApiError::Unauthorized) => {
            if let Err(error) = store.clear() {
                eprintln!("luncher: cannot remove the session from the keychain: {error}");
            }
            Err(CommandError::signed_out())
        }
        Err(error) => Err(CommandError::other(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use luncher_api::{Member, fixture};

    use super::*;
    use crate::fakes::{FakeApiClient, FakeSessionStore};

    fn block_on<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    fn session() -> StoredSession {
        let member: Member = serde_json::from_str(fixture("me_response.json")).unwrap();
        StoredSession {
            token: "stored-token".to_owned(),
            expires_at_ms: i64::MAX,
            member,
        }
    }

    fn answering(status: u16, body: &str) -> FakeApiClient {
        FakeApiClient {
            send: Ok((status, body.to_owned())),
            ..FakeApiClient::default()
        }
    }

    #[test]
    fn without_a_session_a_call_is_signed_out_and_reaches_no_server() {
        let store = FakeSessionStore::default();
        let client = answering(200, "[]");

        let result = block_on(list_places(&store, &client));

        assert!(result.unwrap_err().signed_out);
        assert!(client.calls().is_empty());
    }

    #[test]
    fn a_call_sends_the_stored_token_and_parses_the_answer() {
        let store = FakeSessionStore::holding(session());
        let client = answering(200, fixture("places_response.json"));

        let places = block_on(list_places(&store, &client)).unwrap();

        let expected: Vec<Place> = serde_json::from_str(fixture("places_response.json")).unwrap();
        assert_eq!(places, expected);
        assert_eq!(client.calls(), ["send GET /v1/places stored-token -"]);
    }

    #[test]
    fn my_restrictions_use_the_signed_in_members_id() {
        let store = FakeSessionStore::holding(session());
        let client = answering(200, fixture("member_restrictions.json"));
        let ids = vec!["restriction-vegetarian".to_owned()];

        block_on(set_my_restrictions(&store, &client, ids)).unwrap();

        let path = format!("/v1/members/{}/restrictions", session().member.id);
        assert_eq!(
            client.calls(),
            [format!(
                r#"send PUT {path} stored-token {{"restriction_ids":["restriction-vegetarian"]}}"#
            )]
        );
    }

    #[test]
    fn a_place_id_is_percent_encoded_in_the_path() {
        let store = FakeSessionStore::holding(session());
        let client = answering(200, fixture("place_response.json"));
        let input: PlaceInput = serde_json::from_str(fixture("place_input.json")).unwrap();

        block_on(edit_place(&store, &client, "a/b c".to_owned(), input)).unwrap();

        assert!(
            client.calls()[0].starts_with("send PUT /v1/places/a%2Fb%20c stored-token "),
            "{:?}",
            client.calls()
        );
    }

    #[test]
    fn a_refused_token_signs_the_member_out() {
        let store = FakeSessionStore::holding(session());
        let client = answering(401, fixture("error_unauthorized.json"));

        let error = block_on(list_restrictions(&store, &client)).unwrap_err();

        assert!(error.signed_out);
        assert_eq!(store.stored(), None);
    }

    #[test]
    fn another_error_keeps_the_session_and_the_server_message() {
        let store = FakeSessionStore::holding(session());
        let client = answering(409, fixture("error_conflict.json"));

        let error = block_on(add_restriction(&store, &client, "Halal".to_owned())).unwrap_err();

        assert!(!error.signed_out);
        assert!(
            error
                .message
                .contains("A Restriction with this name already exists."),
            "{}",
            error.message
        );
        assert_eq!(store.stored(), Some(session()));
    }

    #[test]
    fn a_nomination_is_made_with_the_place_id_only() {
        let store = FakeSessionStore::holding(session());
        let client = answering(201, fixture("nomination_response.json"));

        let nomination =
            block_on(nominate(&store, &client, "place-green-bowl".to_owned())).unwrap();

        let expected: Nomination =
            serde_json::from_str(fixture("nomination_response.json")).unwrap();
        assert_eq!(nomination, expected);
        assert_eq!(
            client.calls(),
            [r#"send POST /v1/nominations stored-token {"place_id":"place-green-bowl"}"#]
        );
    }

    #[test]
    fn a_withdrawal_accepts_an_empty_answer() {
        let store = FakeSessionStore::holding(session());
        let client = answering(204, "");

        block_on(withdraw_nomination(
            &store,
            &client,
            "nomination-1".to_owned(),
        ))
        .unwrap();

        assert_eq!(
            client.calls(),
            ["send DELETE /v1/nominations/nomination-1 stored-token -"]
        );
    }

    #[test]
    fn map_config_asks_the_server_and_parses_each_answer() {
        for name in [
            "map_config_configured.json",
            "map_config_not_configured_with_office.json",
        ] {
            let store = FakeSessionStore::holding(session());
            let client = answering(200, fixture(name));

            let config = block_on(map_config(&store, &client)).unwrap();

            let expected: MapConfigResponse = serde_json::from_str(fixture(name)).unwrap();
            assert_eq!(config, expected, "{name}");
            assert_eq!(client.calls(), ["send GET /v1/map-config stored-token -"]);
        }
    }

    #[test]
    fn an_unreachable_server_keeps_the_session() {
        let store = FakeSessionStore::holding(session());
        let client = FakeApiClient {
            send: Err(ApiError::Unreachable("connection refused".to_owned())),
            ..FakeApiClient::default()
        };

        let error = block_on(list_places(&store, &client)).unwrap_err();

        assert!(!error.signed_out);
        assert_eq!(store.stored(), Some(session()));
    }
}
