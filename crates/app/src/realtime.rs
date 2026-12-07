//! Keeps a WebSocket to today's Lunch events open while a member is signed in. Each event
//! goes to the window as a `lunch-event`; a started Lunch and a Result also go to an OS
//! notification. Each new connection emits `lunch-reconnected` so the window reloads
//! today's Lunch and sees what changed while it was away. A connection that stops
//! answering pings, or that lived through a sleep of the computer, is dropped and opened
//! again.

use std::time::{Duration, Instant, SystemTime};

use futures_util::{SinkExt, StreamExt};
use luncher_api::LunchEvent;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use crate::api_client::SharedApiClient;
use crate::lunch;
use crate::session::SharedSessionStore;

/// Wait before the next connection attempt.
const RETRY: Duration = Duration::from_secs(5);
/// How often an open connection checks the session and the date, and pings the server
/// when it heard nothing.
const CHECK: Duration = Duration::from_secs(30);

/// True when a connection should be dropped: nothing came from the server for
/// `silent_for` (pongs count), or `wall_gap` of wall-clock time passed between two checks,
/// which means the computer slept. Either is more than two checks.
fn is_stale(silent_for: Duration, wall_gap: Duration) -> bool {
    silent_for > 2 * CHECK || wall_gap > 2 * CHECK
}

/// The local calendar day, `YYYY-MM-DD`.
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// `millis` since the Unix epoch as local `HH:MM`.
pub fn local_clock(millis: i64) -> String {
    chrono::DateTime::from_timestamp_millis(millis)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Starts the listener for the life of the app.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            listen_once(&app).await;
            tokio::time::sleep(RETRY).await;
        }
    });
}

/// One connection: returns when it drops, the member signs out or the day changes.
async fn listen_once(app: &AppHandle) {
    let store = app.state::<SharedSessionStore>();
    let client = app.state::<SharedApiClient>();
    let Ok(Some(session)) = store.load() else {
        return;
    };
    let date = today();
    let Ok(mut request) = lunch::events_url(client.server_url(), &date).into_client_request()
    else {
        return;
    };
    let Ok(bearer) = HeaderValue::from_str(&format!("Bearer {}", session.token)) else {
        return;
    };
    request.headers_mut().insert("authorization", bearer);
    let mut socket =
        match tokio::time::timeout(RETRY, tokio_tungstenite::connect_async(request)).await {
            Ok(Ok((socket, _))) => socket,
            Ok(Err(error)) => {
                eprintln!("luncher: cannot open the Lunch events: {error}");
                return;
            }
            Err(_) => {
                eprintln!("luncher: the Lunch events did not answer within {RETRY:?}");
                return;
            }
        };
    let _ = app.emit("lunch-reconnected", &date);
    let mut heard_at = Instant::now();
    let mut checked_at = SystemTime::now();
    loop {
        let next = tokio::time::timeout(CHECK, socket.next()).await;
        let same_session =
            matches!(store.load(), Ok(Some(current)) if current.token == session.token);
        let wall_gap = checked_at.elapsed().unwrap_or_default();
        checked_at = SystemTime::now();
        if !same_session || today() != date || is_stale(heard_at.elapsed(), wall_gap) {
            return;
        }
        if matches!(next, Ok(Some(Ok(_)))) {
            heard_at = Instant::now();
        }
        match next {
            Err(_) => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    return;
                }
            }
            Ok(None | Some(Err(_))) => return,
            Ok(Some(Ok(Message::Text(text)))) => {
                let Ok(event) = serde_json::from_str::<LunchEvent>(&text) else {
                    continue;
                };
                let _ = app.emit("lunch-event", &event);
                if let Some(notice) = lunch::notice_for(&event, &session.member.id, local_clock) {
                    if let Err(error) = app
                        .notification()
                        .builder()
                        .title(notice.title)
                        .body(notice.body)
                        .show()
                    {
                        eprintln!("luncher: cannot show a notification: {error}");
                    }
                }
            }
            Ok(Some(Ok(_))) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_connection_that_answered_recently_is_alive() {
        assert!(!is_stale(SECOND, CHECK + SECOND));
        assert!(!is_stale(2 * CHECK, CHECK));
    }

    #[test]
    fn a_connection_silent_for_two_checks_is_stale() {
        assert!(is_stale(2 * CHECK + SECOND, CHECK));
    }

    #[test]
    fn a_wall_clock_jump_means_the_computer_slept_and_the_connection_is_stale() {
        assert!(is_stale(SECOND, 2 * CHECK + SECOND));
    }
}
