//! Headless codec core for the MHW: Iceborne save editor.
//!
//! The whole crate is UI-agnostic: `crypto` knows the file format, `model`
//! projects the decrypted image, `data` owns the static dictionaries, `session`
//! holds the open document and `commands` is the thin IPC skin.

mod commands;
pub mod crypto;
pub mod data;
pub mod model;
mod session;

pub fn run() {
    use tauri::Manager;

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(session::AppState::default())
        .setup(|app: &mut tauri::App| {
            // `SAVE FORGE <path>` — dragging a save onto the executable (or a
            // shortcut) opens it straight away. Failures stay silent: the UI
            // still offers the picker.
            if let Some(path) = std::env::args().nth(1) {
                if let Ok(save) = session::LoadedSave::open(std::path::Path::new(&path)) {
                    let state: tauri::State<session::AppState> = app.state();
                    let guard = state.save.lock();
                    if let Ok(mut slot) = guard {
                        *slot = Some(save);
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::core_meta,
            commands::scan_saves,
            commands::open_save,
            commands::close_save,
            commands::get_summary,
            commands::query_items,
            commands::verify_roundtrip,
            commands::write_save,
            commands::update_character,
            commands::list_equipment,
            commands::update_equipment,
            commands::box_index,
            commands::set_item_amount,
            commands::item_holdings,
            commands::snapshots,
            commands::restore_snapshot,
            commands::delete_snapshot,
            commands::clear_snapshots,
            commands::undo,
            commands::discard_changes,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SAVE FORGE");
}
