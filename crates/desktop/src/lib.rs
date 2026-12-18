//! Umpire desktop application: the web client in a window. The game server runs inside the
//! same process once the umpire chooses to host.

use std::net::{Ipv4Addr, SocketAddr};

use kriegsspiel_server::{DEFAULT_PORT, Game, model::Doc};
use tauri::State;
use tauri::async_runtime::Mutex;
use tokio::net::TcpListener;

/// Whether this app has started its game server. The server lasts as long as the app, so
/// hosting again, as after the window reloads, carries on with the game already running.
///
/// An async mutex, because the lock is held across the bind: a second call waits for the
/// first and then sees it done, instead of both binding.
#[derive(Default)]
struct Hosting(Mutex<bool>);

/// Start the game server on this machine. Answers once it is listening, so a port already in
/// use reaches the umpire as an error rather than their window joining whatever holds it.
#[tauri::command]
async fn host_game(hosting: State<'_, Hosting>) -> Result<(), String> {
    let mut hosting = hosting.0.lock().await;
    if *hosting {
        return Ok(());
    }
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_PORT));
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|err| format!("Could not host on port {DEFAULT_PORT}: {err}"))?;
    tauri::async_runtime::spawn(async move {
        if let Err(err) = kriegsspiel_server::serve(listener, Game::new(Doc::demo())).await {
            eprintln!("game server stopped: {err}");
        }
    });
    *hosting = true;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(all(debug_assertions, target_os = "macos"))]
    let builder = reload_menu::install(builder);

    builder
        .manage(Hosting::default())
        .invoke_handler(tauri::generate_handler![host_game])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(all(debug_assertions, target_os = "macos"))]
mod reload_menu {
    use tauri::menu::{Menu, MenuItem, Submenu};
    use tauri::{Builder, Manager, Wry};

    const RELOAD: &str = "reload";

    pub fn install(builder: Builder<Wry>) -> Builder<Wry> {
        builder
            .menu(|app| {
                let menu = Menu::default(app)?;
                let reload = MenuItem::with_id(app, RELOAD, "Reload", true, Some("CmdOrCtrl+R"))?;
                menu.append(&Submenu::with_items(app, "Develop", true, &[&reload])?)?;
                Ok(menu)
            })
            .on_menu_event(|app, event| {
                if event.id() == RELOAD
                    && let Some(window) = app.get_webview_window("main")
                    && let Err(err) = window.reload()
                {
                    eprintln!("reload failed: {err}");
                }
            })
    }
}
