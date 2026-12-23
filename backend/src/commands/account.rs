use tauri::{Manager, State};

use crate::db::Database;
use crate::error::AppError;

/// Logs in with an AT Protocol App Password and stores account metadata in SQLite.
///
/// # Errors
///
/// Returns [`AppError`] if authentication or database write fails.
#[tauri::command]
pub async fn auth_login_app_password(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    handle: String,
    password: String,
) -> Result<crate::auth::AccountSummary, AppError> {
    let session = crate::auth::login_with_app_password(&http, &handle, &password).await?;
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    crate::auth::session_store::save_session(&session, &fallback_dir)?;
    db.upsert_account(
        &session.did,
        &session.handle,
        &session.pds_url,
        "app_password",
    )?;
    Ok(crate::auth::AccountSummary {
        did: session.did,
        handle: session.handle,
        pds_url: session.pds_url,
        auth_type: "app_password".to_string(),
        is_active: true,
    })
}

/// Logs in using AT Protocol OAuth 2.1 loopback flow (opens the system browser).
///
/// # Errors
///
/// Returns [`AppError`] if authorization, browser launch, callback, or database write fails.
#[tauri::command]
pub async fn auth_login_oauth(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    handle: String,
    locale: Option<String>,
) -> Result<crate::auth::AccountSummary, AppError> {
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    let result =
        crate::auth::oauth::login_with_oauth(&app, &handle, &fallback_dir, locale.as_deref())
            .await?;
    let actor = crate::atproto::resolve_actor(http.inner(), &result.did).await?;
    let typed_handle = handle.trim().trim_start_matches('@');
    let handle_value = actor
        .handle
        .clone()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            (!typed_handle.is_empty() && !typed_handle.starts_with("did:"))
                .then(|| typed_handle.to_string())
        })
        .unwrap_or_else(|| result.did.clone());
    db.upsert_account(&result.did, &handle_value, &actor.pds_url, "oauth")?;
    Ok(crate::auth::AccountSummary {
        did: result.did,
        handle: handle_value,
        pds_url: actor.pds_url,
        auth_type: "oauth".to_string(),
        is_active: true,
    })
}

/// Lists saved AT Protocol accounts.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub async fn accounts_list(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
) -> Result<Vec<crate::auth::AccountSummary>, AppError> {
    let mut accounts = db.list_accounts()?;
    for account in &mut accounts {
        if account.handle.trim().is_empty() || account.handle.starts_with("did:") {
            if let Ok(profile) =
                crate::atproto::get_actor_profile(http.inner(), &account.did).await
            {
                if !profile.handle.is_empty() {
                    db.update_account_handle(&account.did, &profile.handle)?;
                    account.handle = profile.handle;
                }
            }
        }
    }
    Ok(accounts)
}

/// Switches the active account to the given DID.
///
/// # Errors
///
/// Returns [`AppError::NotFound`] if the account does not exist, or [`AppError`] on DB failure.
#[tauri::command]
pub fn accounts_switch(db: State<'_, Database>, did: String) -> Result<(), AppError> {
    db.switch_active_account(&did)
}

/// Lists locally muted actors.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mutes_list(db: State<'_, Database>) -> Result<Vec<crate::db::MutedActor>, AppError> {
    db.list_muted_actors()
}

/// Adds an actor to the local mute list.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mutes_add(
    db: State<'_, Database>,
    did: String,
    handle: Option<String>,
) -> Result<(), AppError> {
    db.add_muted_actor(&did, handle.as_deref())
}

/// Removes an actor from the local mute list.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn mutes_remove(db: State<'_, Database>, did: String) -> Result<(), AppError> {
    db.remove_muted_actor(&did)
}

/// Exports cached documents and drafts to `format` (`zip` or `json`) in the downloads folder.
///
/// # Errors
///
/// Returns [`AppError`] if path resolution, database reads, or file writes fail.
#[tauri::command]
pub fn export_data(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    format: String,
) -> Result<String, AppError> {
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|err| AppError::Io(err.to_string()))?;
    crate::transfer::export_data(db.inner(), &dir, &format)
}

/// Imports drafts from Markdown, WordPress/RSS/Atom XML, or WhiteWind.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] for unknown sources, or [`AppError`] on I/O/network errors.
#[tauri::command]
pub async fn import_data(
    db: State<'_, Database>,
    http: State<'_, reqwest::Client>,
    source: String,
    path: String,
) -> Result<usize, AppError> {
    let accounts = db.list_accounts()?;
    let account_did = accounts
        .into_iter()
        .find(|a| a.is_active)
        .map_or_else(|| "local".to_string(), |a| a.did);
    match source.as_str() {
        "markdown" => {
            crate::transfer::import_markdown(db.inner(), std::path::Path::new(&path), &account_did)
        }
        "wordpress" | "rss" | "atom" => {
            crate::transfer::import_feed(db.inner(), std::path::Path::new(&path), &account_did)
        }
        "whitewind" => {
            crate::transfer::import_whitewind(db.inner(), http.inner(), &path, &account_did).await
        }
        other => Err(AppError::InvalidInput(format!(
            "unsupported import source: {other}"
        ))),
    }
}

/// Opens the native system print dialog for the current webview window.
///
/// # Errors
///
/// Returns [`AppError::Io`] if triggering print fails.
#[tauri::command]
pub fn app_print(window: tauri::WebviewWindow) -> Result<(), AppError> {
    window.print().map_err(|err| AppError::Io(err.to_string()))
}

/// Sets the backend locale used for localized errors and OAuth completion pages.
#[tauri::command]
pub fn settings_set_locale(locale: String) {
    crate::i18n::set_locale(&locale);
}

/// Logs out an account and removes its metadata from SQLite.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn auth_logout(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    did: String,
) -> Result<(), AppError> {
    let fallback_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Io(err.to_string()))?
        .join("sessions");
    crate::auth::session_store::delete_session(&did, &fallback_dir)?;
    crate::auth::oauth_store::delete_oauth_session(&did, &fallback_dir);
    db.delete_account(&did)
}

/// Sets the tray title to the unread article count (pass 0 to clear).
#[tauri::command]
pub fn update_tray_unread(count: u32, app: tauri::AppHandle) {
    crate::desktop::set_tray_unread(&app, count);
}

/// Shows a desktop notification; clicking it emits `notification://open`.
///
/// # Errors
///
/// Returns [`AppError::Notification`] if the notification cannot be shown.
#[tauri::command]
pub fn show_desktop_notification(
    app: tauri::AppHandle,
    id: i32,
    title: String,
    body: String,
    target: String,
    subject: Option<String>,
) -> Result<(), AppError> {
    crate::desktop::show_desktop_notification(&app, id, &title, &body, &target, subject.as_deref())
}

/// Returns the number of unread cached articles (excluding muted authors and future posts).
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn unread_document_count(db: State<'_, Database>) -> Result<u32, AppError> {
    db.count_unread_documents()
}

/// Reads a persisted setting value.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn settings_get(db: State<'_, Database>, key: String) -> Result<Option<String>, AppError> {
    db.get_setting(&key)
}

/// Persists a setting value.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn settings_set(db: State<'_, Database>, key: String, value: String) -> Result<(), AppError> {
    db.set_setting(&key, &value)
}

/// Returns the hidden-label list (`["nsfw", ...]`).
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn label_rules_get(db: State<'_, Database>) -> Result<Vec<String>, AppError> {
    db.hidden_labels()
}

/// Persists the hidden-label list.
///
/// # Errors
///
/// Returns [`AppError`] on database failure.
#[tauri::command]
pub fn label_rules_set(db: State<'_, Database>, labels: Vec<String>) -> Result<(), AppError> {
    db.set_hidden_labels(&labels)
}
