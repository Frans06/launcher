//! Keeps a WebSocket to today's Lunch events open while a member is signed in. Each event
//! goes to the window as a `lunch-event`; a started Lunch and a Result also go to an OS
//! notification.

use std::time::Duration;

use futures_util::StreamExt;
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
/// How often an open connection checks the session and the date.
const CHECK: Duration = Duration::from_secs(30);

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
    let mut socket = match tokio_tungstenite::connect_async(request).await {
        Ok((socket, _)) => socket,
        Err(error) => {
            eprintln!("luncher: cannot open the Lunch events: {error}");
            return;
        }
    };
    loop {
        let next = tokio::time::timeout(CHECK, socket.next()).await;
        let same_session =
            matches!(store.load(), Ok(Some(current)) if current.token == session.token);
        if !same_session || today() != date {
            return;
        }
        match next {
            Err(_) => {}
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
