//! Today's Lunch: read it, send it commands, and turn its realtime events into OS
//! notifications.

use luncher_api::{BallotResponse, Format, Lunch, LunchCommand, LunchEvent, LunchResponse};
use serde::Serialize;

use crate::api_client::{ApiClient, HttpMethod};
use crate::places::{CommandError, call, encode_segment};
use crate::session::{SessionStore, StoredSession};

/// What the Lunch screen shows: the day it is about and that day's Lunch, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TodayLunch {
    /// The local calendar day, `YYYY-MM-DD`.
    pub date: String,
    pub lunch: Option<Lunch>,
}

/// The day's Lunch on the server.
pub async fn read(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    date: String,
) -> Result<TodayLunch, CommandError> {
    let path = |_: &StoredSession| format!("/v1/lunches/{}", encode_segment(&date));
    let response: LunchResponse = call(store, client, HttpMethod::Get, path, None::<()>).await?;
    Ok(TodayLunch {
        date,
        lunch: response.lunch,
    })
}

/// Sends `command` to the day's Lunch as the signed-in member.
pub async fn send(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    date: String,
    command: LunchCommand,
) -> Result<TodayLunch, CommandError> {
    let path = |_: &StoredSession| format!("/v1/lunches/{}/commands", encode_segment(&date));
    let response: LunchResponse =
        call(store, client, HttpMethod::Post, path, Some(command)).await?;
    Ok(TodayLunch {
        date,
        lunch: response.lunch,
    })
}

/// The day's ballot, without Candidates over `max_walk_minutes` when it is given.
pub async fn ballot(
    store: &(impl SessionStore + ?Sized),
    client: &(impl ApiClient + ?Sized),
    date: String,
    max_walk_minutes: Option<u32>,
) -> Result<BallotResponse, CommandError> {
    let path = |_: &StoredSession| {
        let path = format!("/v1/lunches/{}/ballot", encode_segment(&date));
        match max_walk_minutes {
            Some(max) => format!("{path}?max_walk_minutes={max}"),
            None => path,
        }
    };
    call(store, client, HttpMethod::Get, path, None::<()>).await
}

/// The WebSocket URL of the day's events: `server_url` with `http` turned into `ws`.
pub fn events_url(server_url: &str, date: &str) -> String {
    let base = server_url
        .strip_prefix("https://")
        .map(|rest| format!("wss://{rest}"))
        .or_else(|| {
            server_url
                .strip_prefix("http://")
                .map(|rest| format!("ws://{rest}"))
        })
        .unwrap_or_else(|| server_url.to_owned());
    format!("{base}/v1/lunches/{}/events", encode_segment(date))
}

/// An OS notification: title and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
}

/// The notification `event` deserves for the member `my_id`, or `None`. `clock` formats a
/// time in milliseconds since the Unix epoch as local wall-clock time. The member who
/// started the Lunch gets no notification for it; everyone gets the Result.
pub fn notice_for(
    event: &LunchEvent,
    my_id: &str,
    clock: impl Fn(i64) -> String,
) -> Option<Notice> {
    let lunch = match event {
        LunchEvent::LunchStarted { lunch } => lunch,
        LunchEvent::Result { lunch } => {
            let (title, body) = match &lunch.winner {
                Some(place) => match lunch.format {
                    Format::EatOut => (
                        "Walkies!",
                        format!(
                            "We go to {}, leaving at {}. Lana is already at the door.",
                            place.name,
                            clock(lunch.departure_time_ms)
                        ),
                    ),
                    Format::OrderIn => (
                        "Food is coming!",
                        format!(
                            "We order from {}, for {}. Lana is guarding the door.",
                            place.name,
                            clock(lunch.departure_time_ms)
                        ),
                    ),
                },
                None => (
                    "No walkies today",
                    "No winner today: no Place got an approval. Lana is eating her own kibble."
                        .to_owned(),
                ),
            };
            return Some(Notice {
                title: title.to_owned(),
                body,
            });
        }
        LunchEvent::LunchChanged { .. } | LunchEvent::Unknown => return None,
    };
    if lunch.started_by_id == my_id {
        return None;
    }
    let format = match lunch.format {
        Format::EatOut => "eat out",
        Format::OrderIn => "order in",
    };
    Some(Notice {
        title: "Lana smells lunch".to_owned(),
        body: format!(
            "{} started today's Lunch: {format}, leaving at {}. Join to vote before Lana starts drooling.",
            lunch.started_by_name,
            clock(lunch.departure_time_ms)
        ),
    })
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

    fn started_event() -> LunchEvent {
        serde_json::from_str(fixture("event_lunch_started.json")).unwrap()
    }

    #[test]
    fn reading_a_day_without_a_lunch_gives_none() {
        let store = FakeSessionStore::holding(session());
        let client = answering(200, fixture("no_lunch_response.json"));

        let today = block_on(read(&store, &client, "2026-12-05".to_owned())).unwrap();

        assert_eq!(
            today,
            TodayLunch {
                date: "2026-12-05".to_owned(),
                lunch: None
            }
        );
        assert_eq!(
            client.calls(),
            ["send GET /v1/lunches/2026-12-05 stored-token -"]
        );
    }

    #[test]
    fn a_command_is_posted_to_the_days_commands() {
        let store = FakeSessionStore::holding(session());
        let client = answering(200, fixture("lunch_response.json"));
        let command: LunchCommand =
            serde_json::from_str(fixture("command_start_lunch.json")).unwrap();

        let today = block_on(send(&store, &client, "2026-12-05".to_owned(), command)).unwrap();

        let expected: LunchResponse = serde_json::from_str(fixture("lunch_response.json")).unwrap();
        assert_eq!(today.lunch, expected.lunch);
        assert_eq!(
            client.calls(),
            [
                r#"send POST /v1/lunches/2026-12-05/commands stored-token {"type":"start_lunch","format":"eat_out","departure_time_ms":1765010000000}"#
            ]
        );
    }

    #[test]
    fn the_ballot_passes_the_walk_time_filter_as_a_query() {
        let store = FakeSessionStore::holding(session());
        let client = answering(200, fixture("ballot_response.json"));

        let ballot = block_on(ballot(&store, &client, "2026-12-05".to_owned(), Some(10))).unwrap();
        block_on(super::ballot(
            &store,
            &client,
            "2026-12-05".to_owned(),
            None,
        ))
        .unwrap();

        let expected: BallotResponse =
            serde_json::from_str(fixture("ballot_response.json")).unwrap();
        assert_eq!(ballot, expected);
        assert_eq!(
            client.calls(),
            [
                "send GET /v1/lunches/2026-12-05/ballot?max_walk_minutes=10 stored-token -",
                "send GET /v1/lunches/2026-12-05/ballot stored-token -",
            ]
        );
    }

    #[test]
    fn the_events_url_uses_the_websocket_scheme() {
        assert_eq!(
            events_url("http://127.0.0.1:8787", "2026-12-05"),
            "ws://127.0.0.1:8787/v1/lunches/2026-12-05/events"
        );
        assert_eq!(
            events_url("https://luncher.example.test", "2026-12-05"),
            "wss://luncher.example.test/v1/lunches/2026-12-05/events"
        );
    }

    #[test]
    fn a_started_lunch_notifies_everyone_but_its_starter() {
        let clock = |_| "12:30".to_owned();

        let notice = notice_for(&started_event(), "member-2", clock).unwrap();

        assert_eq!(notice.title, "Lana smells lunch");
        assert_eq!(
            notice.body,
            "Ada started today's Lunch: eat out, leaving at 12:30. Join to vote before Lana starts drooling."
        );
        assert_eq!(notice_for(&started_event(), "member-1", clock), None);
    }

    #[test]
    fn a_result_notifies_everyone_with_the_winner_and_departure() {
        let event: LunchEvent = serde_json::from_str(fixture("event_result.json")).unwrap();

        for member in ["member-1", "member-2"] {
            let notice = notice_for(&event, member, |_| "12:30".to_owned()).unwrap();
            assert_eq!(notice.title, "Walkies!");
            assert_eq!(
                notice.body,
                "We go to Green Bowl, leaving at 12:30. Lana is already at the door."
            );
        }
    }

    #[test]
    fn an_order_in_result_names_the_place_to_order_from() {
        let mut event: LunchEvent = serde_json::from_str(fixture("event_result.json")).unwrap();
        let LunchEvent::Result { lunch } = &mut event else {
            unreachable!()
        };
        lunch.format = Format::OrderIn;

        let notice = notice_for(&event, "member-2", |_| "12:30".to_owned()).unwrap();

        assert_eq!(notice.title, "Food is coming!");
        assert_eq!(
            notice.body,
            "We order from Green Bowl, for 12:30. Lana is guarding the door."
        );
    }

    #[test]
    fn a_result_with_no_winner_says_so() {
        let event: LunchEvent =
            serde_json::from_str(fixture("event_result_no_winner.json")).unwrap();

        let notice = notice_for(&event, "member-2", |_| "12:30".to_owned()).unwrap();

        assert_eq!(notice.title, "No walkies today");
        assert_eq!(
            notice.body,
            "No winner today: no Place got an approval. Lana is eating her own kibble."
        );
    }

    #[test]
    fn other_events_notify_nobody() {
        let changed: LunchEvent =
            serde_json::from_str(fixture("event_lunch_changed.json")).unwrap();

        assert_eq!(notice_for(&changed, "member-2", |_| String::new()), None);
        assert_eq!(
            notice_for(&LunchEvent::Unknown, "member-2", |_| String::new()),
            None
        );
    }
}
