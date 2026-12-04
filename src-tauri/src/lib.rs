mod backend;
mod diagnostics;
mod updater;

use tauri::Emitter;

/// Keep one bounded log file in the app log directory.
///
/// The log is useful in a diagnostics report but must never grow without a
/// limit, so the plugin rotates it away once it reaches the size cap.
fn setup_logging(app: &mut tauri::App) -> tauri::Result<()> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

    app.handle().plugin(
        tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .rotation_strategy(RotationStrategy::KeepOne)
            .max_file_size(diagnostics::LOG_MAX_FILE_SIZE)
            .target(Target::new(TargetKind::LogDir {
                file_name: Some(diagnostics::LOG_FILE_NAME.to_string()),
            }))
            .target(Target::new(TargetKind::Stdout))
            .build(),
    )?;

    log::info!(
        "Nodlith {} started on {} ({})",
        app.package_info().version,
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    Ok(())
}

/// Native macOS menu.
///
/// The default menu quits without letting the interface save or ask about
/// unsaved notes, and its About item is a system panel instead of the app
/// dialog. This menu routes those three commands through the interface and
/// keeps the standard Edit roles so copy, paste, and undo work in the webview.
fn setup_native_menu(app: &mut tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    let about = MenuItem::with_id(app, "about", "About Nodlith", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?;
    let quit = MenuItem::with_id(app, "quit", "Quit Nodlith", true, Some("CmdOrCtrl+Q"))?;

    let application = Submenu::with_items(
        app,
        "Nodlith",
        true,
        &[
            &about,
            &PredefinedMenuItem::separator(app)?,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;

    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::bring_all_to_front(app, None)?,
        ],
    )?;

    app.set_menu(Menu::with_items(app, &[&application, &edit, &window])?)?;

    app.on_menu_event(|app, event| {
        let name = match event.id().as_ref() {
            "about" => "menu://about",
            "settings" => "menu://settings",
            "quit" => "menu://quit",
            _ => return,
        };
        let _ = app.emit(name, ());
    });

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(nodlith_runtime::SharedWorkspace::default())
        .manage(updater::UpdaterState::default())
        .manage(backend::WatchState::default())
        .invoke_handler(tauri::generate_handler![
            backend::desktop_platform,
            backend::default_vault,
            backend::open_vault,
            backend::close_vault,
            backend::read_note,
            backend::save_note,
            backend::create_note,
            backend::trash_note,
            backend::trash_folder,
            backend::list_trash,
            backend::restore_trash,
            backend::purge_trash,
            backend::empty_trash,
            backend::create_folder,
            backend::move_entry,
            backend::rename_entry,
            backend::undo_last,
            backend::redo_last,
            backend::history_state,
            backend::read_media,
            backend::open_location,
            backend::search,
            backend::tags,
            backend::graph,
            backend::backlinks,
            backend::unresolved_links,
            backend::quit_app,
            backend::read_settings,
            backend::write_settings,
            backend::reset_settings,
            backend::diagnostics,
            backend::updater_ready,
            backend::read_session,
            backend::write_session,
            backend::export_vault,
            backend::import_vault,
            backend::read_recovery,
            backend::write_recovery,
            backend::clear_recovery,
            updater::check_update,
            updater::download_update,
            updater::install_downloaded,
            updater::cancel_update
        ])
        .setup(|app| {
            // macOS keeps its native decorations and traffic lights, so the
            // native menu is only installed there. The menu code is compiled on
            // every desktop target to keep one binary honest.
            if cfg!(target_os = "macos") {
                setup_native_menu(app)?;
            }
            setup_logging(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
