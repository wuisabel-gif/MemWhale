//! MemoryWhale desktop: a window onto the same local store the CLI and the
//! agent hooks write. `store` reads it; `tray` keeps watching from the menu bar.

use std::sync::Mutex;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

mod store;
mod tray;

struct AppState {
    db: Mutex<rusqlite::Connection>,
}

pub fn run() {
    let conn = store::open().expect("failed to open the MemoryWhale database");

    tauri::Builder::default()
        // First, so a second launch exits before it sets up anything else:
        // it brings the running window forward, unless it is the hidden
        // start-at-login launch, which has nothing to show.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !tray::started_hidden(args.into_iter()) {
                tray::show(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            // On macOS the default is a launch agent.
            tauri_plugin_autostart::Builder::new()
                .arg(tray::HIDDEN_ARG)
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        tray::show(app);
                    }
                })
                .build(),
        )
        .manage(AppState {
            db: Mutex::new(conn),
        })
        .invoke_handler(tauri::generate_handler![
            store::overview,
            store::recall_history,
            store::list_runs,
            store::run_detail,
            store::search,
            store::list_lessons,
            store::add_lesson,
            store::approve_lesson,
            store::delete_lesson,
            store::retire_lesson,
            store::correct_lesson,
            store::knowledge_import,
            store::knowledge_list,
            store::knowledge_decide,
            store::knowledge_decide_all,
            store::knowledge_delete,
            store::knowledge_pack
        ])
        .setup(|app| {
            tray::install(app)?;
            // The window starts hidden (tauri.conf.json): show it unless the
            // start-at-login entry launched us to wait in the tray.
            if !tray::started_hidden(std::env::args()) {
                tray::show(app.handle());
            }
            // Another app may own the hotkey; the tray still opens the window.
            if let Err(e) = app.global_shortcut().register(tray::HOTKEY) {
                eprintln!("MemoryWhale: could not register {}: {e}", tray::HOTKEY);
            }
            tray::watch(app.handle().clone());
            Ok(())
        })
        // Closing the window keeps MemoryWhale in the menu bar, still watching.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building MemoryWhale")
        .run(|app, event| {
            // Clicking the Dock icon brings the hidden window back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                tray::show(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
