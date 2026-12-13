mod commands;
mod config;
mod copy;
mod error;
mod inbox;
mod index;
mod library;
mod models;
mod scan;
mod templates;
mod transfer;
mod validate;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(copy::CopyGuard::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::init_library,
            commands::create_workspace,
            commands::rename_workspace,
            commands::list_workspace_content,
            commands::create_project,
            commands::rename_project,
            commands::list_project_cards,
            commands::save_card_prompt,
            commands::list_assets,
            commands::init_asset_dirs,
            commands::read_asset_document,
            commands::import_asset_images,
            commands::sync_search_index,
            commands::search_library,
            commands::list_download_files,
            commands::paste_files,
            commands::open_directory,
            commands::list_project_templates,
            commands::migrate_legacy_layout,
            commands::copy_project,
            commands::switch_library,
            commands::set_last_workspace
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
