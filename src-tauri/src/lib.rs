mod backend;
mod updater;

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
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
