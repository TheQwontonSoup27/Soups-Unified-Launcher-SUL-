//! Tauri container. All real logic lives in `sul-core`; commands here stay thin.

use std::path::PathBuf;
use std::sync::Mutex;

mod asks;
mod commands;
mod one_window;
mod online;
mod pictures;
mod rest;
mod unseen;

use serde::Serialize;
use sul_core::portability::{self, InstallMode};
use sul_launcher::capability::Status;
use sul_launcher::discord::{IpcTransport, Presence, PublishOutcome, RichPresence};
use tauri::Manager;

/// Environment variable that overrides the detected app root (useful in development,
/// where the executable lives in `target/debug`).
const APP_ROOT_ENV: &str = "SUL_APP_ROOT";

/// Environment variable holding the Discord application (client) id. It is an identifier,
/// not a secret, but it is still read from the environment rather than baked into source
/// (see `docs/discord.md`).
const DISCORD_CLIENT_ID_ENV: &str = "SUL_DISCORD_CLIENT_ID";

/// The folder that holds the launcher: `SUL_APP_ROOT` if set, otherwise the
/// directory containing the executable.
fn app_root() -> PathBuf {
    if let Some(root) = std::env::var_os(APP_ROOT_ENV) {
        return PathBuf::from(root);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[derive(Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    install_mode: InstallMode,
    app_root: String,
}

/// First wired command: proves the UI -> Tauri -> `sul-core` path end to end.
#[tauri::command]
fn app_info() -> AppInfo {
    // The Windows window check waits for this line (.github/scripts/open-window.ps1).
    tracing::info!("the interface is connected");
    let root = app_root();
    AppInfo {
        name: "Soups Unified Launcher",
        version: env!("CARGO_PKG_VERSION"),
        install_mode: portability::detect_mode(&root),
        app_root: root.display().to_string(),
    }
}

/// Holds the live Discord connection while the global Rich Presence switch is on.
#[derive(Default)]
struct DiscordState(Mutex<Option<RichPresence<IpcTransport>>>);

/// What the launcher shows while it is open. Only the asset key for the small corner image
/// is user-chosen; Discord draws that image at a size the activity payload cannot change.
fn idle_presence(small_image: Option<String>) -> Presence {
    Presence {
        details: "Browsing the launcher".to_owned(),
        small_image: small_image.unwrap_or_default(),
        small_text: "Soups Unified Launcher".to_owned(),
        ..Presence::default()
    }
}

/// Global Rich Presence switch. Returns "on" / "off", or an error message the UI shows.
///
/// Opt-in: nothing connects to Discord until this is called with `enabled = true`. Calling it
/// again while on re-publishes, which is how a changed `small_image` asset key takes effect.
#[tauri::command]
fn discord_set_enabled(
    enabled: bool,
    small_image: Option<String>,
    state: tauri::State<'_, DiscordState>,
) -> Result<String, String> {
    commands::answer(show_on_discord(enabled, small_image, &state))
}

fn show_on_discord(
    enabled: bool,
    small_image: Option<String>,
    state: &DiscordState,
) -> Result<String, String> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "internal lock error".to_owned())?;

    if !enabled {
        if let Some(mut rp) = guard.take() {
            rp.set_enabled(false).map_err(|e| e.to_string())?;
        }
        return Ok("off".to_owned());
    }

    let presence = idle_presence(small_image);
    if let Some(rp) = guard.as_mut() {
        publish_idle(rp, &presence)?;
        return Ok("on".to_owned());
    }

    let client_id = std::env::var(DISCORD_CLIENT_ID_ENV).map_err(|_| {
        format!(
            "Discord application ID not set. See docs/discord.md (environment variable {DISCORD_CLIENT_ID_ENV})."
        )
    })?;
    let transport = IpcTransport::connect().map_err(|e| e.to_string())?;
    let mut rp = RichPresence::new(&client_id, transport);
    rp.connect().map_err(|e| e.to_string())?;
    rp.set_enabled(true).map_err(|e| e.to_string())?;
    publish_idle(&mut rp, &presence)?;
    *guard = Some(rp);
    Ok("on".to_owned())
}

fn publish_idle(rp: &mut RichPresence<IpcTransport>, presence: &Presence) -> Result<(), String> {
    match rp
        .publish(Status::Experimental, presence)
        .map_err(|e| e.to_string())?
    {
        PublishOutcome::Sent => Ok(()),
        other => Err(format!("presence not published: {other:?}")),
    }
}

/// Every command the webview may call. One list, used by the app and by the IPC tests, so a command
/// cannot be tested without being registered (or registered without being reachable).
fn handlers<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        app_info,
        discord_set_enabled,
        commands::list_games,
        commands::scan_games_command,
        commands::look_for_games,
        commands::library_mark_adult,
        commands::get_game_matrix,
        commands::update_feature_tick,
        commands::launch_game_command,
        commands::play_game,
        commands::play_programs,
        commands::play_now,
        commands::warm_games,
        commands::warm_view,
        commands::warm_start,
        commands::warm_stop,
        commands::fast_drive,
        commands::show_in_steam,
        commands::newest_version,
        commands::game_versions,
        commands::crashes_view,
        commands::game_cover,
        commands::hours_view,
        commands::hours_forget,
        commands::achievements_view,
        commands::achievements_of,
        commands::store_page,
        commands::steam_tags,
        online::online_view,
        online::online_save_key,
        online::online_remove_key,
        online::online_adult_too,
        online::online_look_up,
        online::online_stop,
        online::online_of,
        online::online_search,
        online::online_small_cover,
        online::online_choose,
        online::online_cards,
        online::fan_art_save_key,
        online::fan_art_remove_key,
        online::fan_art_of,
        online::fan_art_search,
        online::fan_art_choose,
        online::online_news,
        commands::folders_view,
        commands::folders_add,
        commands::folders_remove,
        commands::manager_view,
        commands::manager_add_root,
        commands::manager_relink_root,
        commands::manager_forget_root,
        commands::manager_import_build,
        commands::manager_register_in_place,
        commands::manager_verify_build,
        commands::manager_activate_build,
        commands::manager_rollback_slot,
        commands::mods_view,
        commands::mods_import,
        commands::mods_verify,
        commands::mods_create_profile,
        commands::mods_edit_profile,
        commands::mods_plan_deploy,
        commands::mods_deploy,
        commands::mods_plan_purge,
        commands::mods_purge,
        commands::mods_undo_purge,
        commands::mods_purge_and_deploy,
        commands::builder_view,
        commands::builder_save_recipe,
        commands::builder_plan_recipe,
        commands::builder_run_recipe,
        commands::builder_read_run,
        commands::builder_verify_run,
        commands::builder_mod_files,
        commands::tools_view,
        commands::tools_register,
        commands::tools_check,
        commands::tools_accept_change,
        commands::tools_plan_run,
        commands::tools_start_run,
        commands::tools_poll_run,
        commands::tools_run_records,
        commands::launch_view,
        commands::launch_start,
        commands::launch_refresh,
        commands::catalogue_view,
        commands::game_detail,
        commands::catalogue_set_categories,
        pictures::pictures_of,
        pictures::picture_small,
        pictures::picture_use,
        pictures::picture_add,
        pictures::pictures_open_folder,
    ]
}

pub fn run() {
    tracing_subscriber::fmt::init();
    // This line and three more ("the window exists", "the library is open", "the interface is connected") say where the time of
    // a start goes; the Windows window check reports them (.github/scripts/open-window.ps1).
    tracing::info!("SUL starts");

    let root = app_root();
    let mode = portability::detect_mode(&root);

    // Before anything is opened: a second SUL for the same data folder shows the first one's window and stops.
    #[cfg(windows)]
    let bell = match one_window::claim((mode == InstallMode::Portable).then_some(root.as_path())) {
        Ok(one_window::Claim::First(bell)) => Some(bell),
        Ok(one_window::Claim::Second) => {
            tracing::info!("SUL is already open; its window was asked to come to the front");
            return;
        }
        Err(error) => {
            // Better a SUL without this protection than no SUL.
            tracing::warn!(%error, "cannot tell whether SUL is already open");
            None
        }
    };

    let context = tauri::generate_context!();
    #[cfg(windows)]
    if let Some(window) = context.config().app.windows.first() {
        unseen::until_painted(&window.title);
    }

    tauri::Builder::default()
        .manage(DiscordState::default())
        .manage(rest::Rest::default())
        .on_permission_request(|_, kind| asks::answer(kind))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                rest::follow(window);
            }
        })
        .setup(move |app| {
            #[cfg(windows)]
            unseen::show();
            tracing::info!("the window exists");
            #[cfg(windows)]
            if let Some(bell) = bell {
                let app = app.handle().clone();
                bell.listen(move || {
                    tracing::info!("SUL was opened again: showing the window that is open");
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.unminimize();
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                });
            }
            let standard = app.path().app_data_dir()?;
            let dir = portability::data_dir(&root, mode, &standard);
            if let Err(error) = std::fs::create_dir_all(&dir) {
                tracing::warn!(path = %dir.display(), %error, "cannot create the data folder");
            }
            let state = commands::AppState::open(&dir.join("library.json"));
            state.keep_counting();
            app.manage(state);
            Ok(())
        })
        .invoke_handler(handlers())
        .build(context)
        .expect("failed to run Soups Unified Launcher")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let counted = app.state::<commands::AppState>().count(true);
                if let Err(error) = counted {
                    tracing::warn!("the last minutes of play are not written down: {error}");
                }
            }
        });
}

#[cfg(test)]
mod ipc_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_presence_carries_only_the_chosen_small_image() {
        let p = idle_presence(Some("team27_corner".into()));
        assert_eq!(p.small_image, "team27_corner");
        assert!(p.large_image.is_empty(), "no large image is claimed");
        assert!(
            p.start_unix.is_none(),
            "no play-time timer for the idle state"
        );

        assert!(idle_presence(None).small_image.is_empty());
    }
}
