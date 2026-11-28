use tauri::{AppHandle, State};
use tw_core::groups::{self, AppGroup, AppGroupUpdate};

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
    let mut changes = state.data.settings.get().app_groups;
    changes
        .update(&id, update)
        .map_err(|err| CommandError::new(ErrorKind::NotFound, err.to_string()))?;
    let saved = settings::save(&app, &state, |s| s.app_groups = changes)?;
    Ok(groups::app_groups(&saved.app_groups))
}
