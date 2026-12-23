pub mod atproto;
pub mod auth;
pub mod commands;
pub mod db;
pub mod error;
pub mod lang;
pub mod reader;

use tauri::Manager;

use crate::db::Database;

/// Starts the Tauri application.
///
/// # Panics
///
/// Panics if the application data directory cannot be resolved, the SQLite database fails to
/// initialize, or the Tauri runtime encounters a fatal error.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let db_path = app
                .path()
                .app_data_dir()
                .map_err(|err| format!("failed to resolve app data dir: {err}"))?
                .join("yomi.db");
            let db = Database::open(&db_path)?;
            let http = reqwest::Client::builder()
                .user_agent(concat!("Yomi/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(|err| format!("failed to build http client: {err}"))?;
            app.manage(db);
            app.manage(http);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::documents_list,
            commands::documents_get,
            commands::documents_search,
            commands::documents_random,
            commands::documents_set_read,
            commands::documents_set_bookmark,
            commands::documents_set_scroll,
            commands::documents_sync_actor,
            commands::documents_fetch_reader,
            commands::actors_search,
            commands::documents_fetch_discover,
            commands::discover_search,
            commands::auth_login_app_password,
            commands::auth_login_oauth,
            commands::accounts_list,
            commands::accounts_switch,
            commands::auth_logout,
            commands::drafts_list,
            commands::drafts_save,
            commands::drafts_delete,
            commands::documents_publish,
            commands::documents_update,
            commands::documents_delete_remote,
            commands::publications_list,
            commands::publications_subscribe,
            commands::subscriptions_list,
            commands::actors_get_profile,
            commands::app_print,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
