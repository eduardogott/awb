//! Tauri shell: thin async commands over `awb-core`.

mod commands;
mod storage;

use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::connect,
            commands::login,
            commands::saved_login,
            commands::login_saved,
            commands::forget_login,
            commands::logout,
            commands::build_list,
            commands::parse_titles,
            commands::load_page,
            commands::preview,
            commands::diff_texts,
            commands::validate_rule,
            commands::genfix_list,
            commands::regex_test,
            commands::undo_edit,
            commands::stop_check,
            commands::save_page,
            commands::read_ruleset,
            commands::write_ruleset,
            commands::write_text_file,
            commands::import_awb_settings,
            storage::store_read,
            storage::store_write,
            storage::store_delete,
            storage::store_list,
            storage::store_location,
        ])
        .run(tauri::generate_context!())
        .expect("error while running awb-rs");
}
