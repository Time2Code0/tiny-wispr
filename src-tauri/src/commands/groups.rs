use std::sync::Arc;
use tauri::{AppHandle, State};

use tw_core::groups::{self, AppGroup, AppGroupChanges, AppGroupUpdate, AppRef, RecentApp};

use crate::commands::settings;
use crate::error::{CommandError, CommandResult, ErrorKind};
use crate::state::AppState;

/// Every App group with the user's changes applied; Other comes last.
#[tauri::command]
pub fn list_app_groups(state: State<'_, AppState>) -> Vec<AppGroup> {
    groups::app_groups(&state.data.settings.get().app_groups)
}

/// Changes one group's settings and returns every group. Emits
/// `settings:changed`.
#[tauri::command]
pub fn update_app_group(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    update: AppGroupUpdate,
) -> CommandResult<Vec<AppGroup>> {
    change_groups(&app, &state, |changes| changes.update(&id, update))
}

/// Puts `app` in group `groupId`, out of any group it was in. Other
/// removes it from its group. Returns every group and emits
/// `settings:changed`.
#[tauri::command]
pub fn place_app(
    handle: AppHandle,
    state: State<'_, AppState>,
    app: AppRef,
    group_id: String,
) -> CommandResult<Vec<AppGroup>> {
    change_groups(&handle, &state, |changes| {
        changes.place_app(&app, &group_id)
    })
}

/// Drops the changes to built-in groups and built-in apps and keeps the
/// apps the user placed themselves. Returns every group and emits
/// `settings:changed`.
#[tauri::command]
pub fn restore_default_groups(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Vec<AppGroup>> {
    change_groups(&app, &state, |changes| {
        changes.restore_defaults();
        Ok(())
    })
}

/// The apps dictated into, most recent first, with the group each is in
/// now, to add to a group.
#[tauri::command]
pub fn list_recent_apps(state: State<'_, AppState>) -> Vec<RecentApp> {
    let apps = state.data.history.read(|history| history.recent_apps());
    groups::with_groups(apps, &state.data.settings.get().app_groups)
}

/// An app's icon as a `data:` URL, or `null` when it has none.
#[tauri::command]
pub async fn app_icon(app_id: String) -> Option<Arc<str>> {
    tauri::async_runtime::spawn_blocking(move || crate::icons::app_icon(&app_id))
        .await
        .ok()
        .flatten()
}

fn change_groups(
    app: &AppHandle,
    state: &AppState,
    change: impl FnOnce(&mut AppGroupChanges) -> Result<(), groups::GroupError>,
) -> CommandResult<Vec<AppGroup>> {
    let mut changes = state.data.settings.get().app_groups;
    change(&mut changes).map_err(group_error)?;
    let saved = settings::save(app, state, |s| s.app_groups = changes)?;
    Ok(groups::app_groups(&saved.app_groups))
}

fn group_error(err: groups::GroupError) -> CommandError {
    let kind = match err {
        groups::GroupError::NotFound => ErrorKind::NotFound,
        groups::GroupError::NoApp | groups::GroupError::UnknownLanguage => ErrorKind::InvalidInput,
    };
    CommandError::new(kind, err.to_string())
}
