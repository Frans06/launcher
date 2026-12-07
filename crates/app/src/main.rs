//! Luncher tray app. Starts at login hidden in the tray, and opens its window from the
//! tray icon, when launched by hand, or when macOS reopens it. The window shows the sign-in screen until the member signs in, then the
//! today's Lunch, Places, Nominations and My Restrictions screens and whether the server is reachable. The session is
//! kept in the OS keychain.
//!
//! `LUNCHER_SERVER_URL` at run time sets the server base URL. The default is
//! `LUNCHER_SERVER_URL` at build time (the release installers set it), else the
//! `wrangler dev` address `http://127.0.0.1:8787`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api_client;
#[cfg(test)]
mod fakes;
mod lunch;
mod places;
mod realtime;
mod session;

use lunch::TodayLunch;
use luncher_api::{
    BallotResponse, LunchCommand, MapConfigResponse, MemberRestrictions, Nomination, Place,
    PlaceInput, Restriction,
};
use places::CommandError;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
#[cfg(feature = "custom-protocol")]
use tauri_plugin_autostart::ManagerExt;

use api_client::{ApiClient, HttpApiClient, SharedApiClient};
use session::{CachedSessionStore, KeychainSessionStore, SessionState, SharedSessionStore};

const DEFAULT_SERVER_URL: &str = match option_env!("LUNCHER_SERVER_URL") {
    Some(url) => url,
    None => "http://127.0.0.1:8787",
};
const MAIN_WINDOW: &str = "main";
/// The login item passes this argument; the app then starts hidden in the tray.
const HIDDEN_ARG: &str = "--hidden";

/// What the window shows about the server.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct ServerStatus {
    server_url: String,
    reachable: bool,
    server_time_ms: Option<i64>,
    error: Option<String>,
}

async fn check_server(client: &(impl ApiClient + ?Sized)) -> ServerStatus {
    let server_url = client.server_url().to_owned();
    match client.health().await {
        Ok(health) => ServerStatus {
            server_url,
            reachable: true,
            server_time_ms: Some(health.server_time_ms),
            error: None,
        },
        Err(error) => ServerStatus {
            server_url,
            reachable: false,
            server_time_ms: None,
            error: Some(error),
        },
    }
}

/// Reports the server status through the [`SharedApiClient`] in managed state.
#[tauri::command]
async fn server_status(client: State<'_, SharedApiClient>) -> Result<ServerStatus, ()> {
    Ok(check_server(client.inner().as_ref()).await)
}

/// The session at window load: restored from the keychain and checked with the server.
#[tauri::command]
async fn session_state(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<SessionState, ()> {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        });
    let now = luncher_core::Timestamp::from_unix_millis(now_ms);
    Ok(session::restore(store.inner().as_ref(), client.inner().as_ref(), now).await)
}

/// Signs in. The error is a message for the sign-in screen.
#[tauri::command]
async fn sign_in(
    email: String,
    password: String,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<SessionState, String> {
    session::sign_in(
        store.inner().as_ref(),
        client.inner().as_ref(),
        &email,
        &password,
    )
    .await
}

/// Signs out on this laptop.
#[tauri::command]
fn sign_out(store: State<'_, SharedSessionStore>) -> Result<SessionState, String> {
    session::sign_out(store.inner().as_ref())
}

#[tauri::command]
async fn list_restrictions(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Vec<Restriction>, CommandError> {
    places::list_restrictions(store.inner().as_ref(), client.inner().as_ref()).await
}

#[tauri::command]
async fn add_restriction(
    name: String,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Restriction, CommandError> {
    places::add_restriction(store.inner().as_ref(), client.inner().as_ref(), name).await
}

#[tauri::command]
async fn my_restrictions(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<MemberRestrictions, CommandError> {
    places::my_restrictions(store.inner().as_ref(), client.inner().as_ref()).await
}

#[tauri::command]
async fn set_my_restrictions(
    restriction_ids: Vec<String>,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<MemberRestrictions, CommandError> {
    places::set_my_restrictions(
        store.inner().as_ref(),
        client.inner().as_ref(),
        restriction_ids,
    )
    .await
}

#[tauri::command]
async fn list_places(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Vec<Place>, CommandError> {
    places::list_places(store.inner().as_ref(), client.inner().as_ref()).await
}

#[tauri::command]
async fn add_place(
    input: PlaceInput,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Place, CommandError> {
    places::add_place(store.inner().as_ref(), client.inner().as_ref(), input).await
}

#[tauri::command]
async fn edit_place(
    place_id: String,
    input: PlaceInput,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Place, CommandError> {
    places::edit_place(
        store.inner().as_ref(),
        client.inner().as_ref(),
        place_id,
        input,
    )
    .await
}

#[tauri::command]
async fn map_config(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<MapConfigResponse, CommandError> {
    places::map_config(store.inner().as_ref(), client.inner().as_ref()).await
}

#[tauri::command]
async fn list_nominations(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Vec<Nomination>, CommandError> {
    places::list_nominations(store.inner().as_ref(), client.inner().as_ref()).await
}

#[tauri::command]
async fn nominate(
    place_id: String,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<Nomination, CommandError> {
    places::nominate(store.inner().as_ref(), client.inner().as_ref(), place_id).await
}

#[tauri::command]
async fn withdraw_nomination(
    nomination_id: String,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<(), CommandError> {
    places::withdraw_nomination(
        store.inner().as_ref(),
        client.inner().as_ref(),
        nomination_id,
    )
    .await
}

/// Today's Lunch, `lunch: null` when nobody started one.
#[tauri::command]
async fn today_lunch(
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<TodayLunch, CommandError> {
    lunch::read(
        store.inner().as_ref(),
        client.inner().as_ref(),
        realtime::today(),
    )
    .await
}

/// Today's ballot, without Candidates over `max_walk_minutes` when it is given.
#[tauri::command]
async fn today_ballot(
    max_walk_minutes: Option<u32>,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<BallotResponse, CommandError> {
    lunch::ballot(
        store.inner().as_ref(),
        client.inner().as_ref(),
        realtime::today(),
        max_walk_minutes,
    )
    .await
}

/// Sends `command` to today's Lunch.
#[tauri::command]
async fn lunch_command(
    command: LunchCommand,
    store: State<'_, SharedSessionStore>,
    client: State<'_, SharedApiClient>,
) -> Result<TodayLunch, CommandError> {
    lunch::send(
        store.inner().as_ref(),
        client.inner().as_ref(),
        realtime::today(),
        command,
    )
    .await
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// True when the process arguments `args` include [`HIDDEN_ARG`].
fn starts_hidden(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|arg| arg == HIDDEN_ARG)
}

fn main() {
    let server_url =
        std::env::var("LUNCHER_SERVER_URL").unwrap_or_else(|_| DEFAULT_SERVER_URL.to_owned());

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .manage::<SharedApiClient>(Box::new(HttpApiClient::new(server_url)))
        .manage::<SharedSessionStore>(Box::new(CachedSessionStore::new(KeychainSessionStore)))
        .invoke_handler(tauri::generate_handler![
            server_status,
            session_state,
            sign_in,
            sign_out,
            list_restrictions,
            add_restriction,
            my_restrictions,
            set_my_restrictions,
            list_places,
            add_place,
            edit_place,
            map_config,
            list_nominations,
            nominate,
            withdraw_nomination,
            today_lunch,
            today_ballot,
            lunch_command
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Embedded builds rewrite the login item on every start, so it points at the
            // current executable. Dev builds load the Vite dev server and never register.
            // A failure to write it goes to stderr and does not stop the app.
            #[cfg(feature = "custom-protocol")]
            if let Err(error) = app.autolaunch().enable() {
                eprintln!("luncher: could not register the login item: {error}");
            }

            realtime::spawn(app.handle().clone());

            let open = MenuItem::with_id(app, "open", "Open Luncher", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let icon = app
                .default_window_icon()
                .cloned()
                .expect("bundle.icon sets the window icon");

            TrayIconBuilder::with_id("luncher")
                .icon(icon)
                .tooltip("Luncher")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            if !starts_hidden(std::env::args()) {
                show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("Luncher failed to start")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show_main_window(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

#[cfg(test)]
mod tests {
    use luncher_api::{HealthResponse, HealthStatus};

    use super::*;
    use crate::fakes::FakeApiClient;

    #[test]
    fn a_launch_by_hand_shows_the_window_and_a_login_launch_does_not() {
        let by_hand = ["/Applications/Luncher.app/Contents/MacOS/luncher"];
        let at_login = [by_hand[0], HIDDEN_ARG];

        assert!(!starts_hidden(by_hand.iter().map(|arg| arg.to_string())));
        assert!(starts_hidden(at_login.iter().map(|arg| arg.to_string())));
    }

    #[test]
    fn a_healthy_server_is_reachable_with_its_clock() {
        let client = FakeApiClient {
            health: Ok(HealthResponse {
                status: HealthStatus::Ok,
                server_time_ms: 1_765_000_000_123,
            }),
            ..FakeApiClient::default()
        };

        let status = tauri::async_runtime::block_on(check_server(&client));

        assert_eq!(
            status,
            ServerStatus {
                server_url: "http://fake.test".to_owned(),
                reachable: true,
                server_time_ms: Some(1_765_000_000_123),
                error: None,
            }
        );
    }

    #[test]
    fn a_failed_health_call_is_unreachable_with_the_reason() {
        let client = FakeApiClient {
            health: Err("connection refused".to_owned()),
            ..FakeApiClient::default()
        };

        let status = tauri::async_runtime::block_on(check_server(&client));

        assert_eq!(
            status,
            ServerStatus {
                server_url: "http://fake.test".to_owned(),
                reachable: false,
                server_time_ms: None,
                error: Some("connection refused".to_owned()),
            }
        );
    }
}
