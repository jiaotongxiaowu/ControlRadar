mod commands;
mod config;
mod error;
mod library;
mod models;
mod validate;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::init_library,
            commands::create_workspace,
            commands::list_workspace_content,
            commands::create_project_type,
            commands::create_project,
            commands::set_last_workspace
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
