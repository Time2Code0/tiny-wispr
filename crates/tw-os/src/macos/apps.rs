use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use tw_core::groups::AppRef;

use crate::apps::app_info;
use crate::{AppInfo, Result};

/// Apps with a Dock icon; background agents and helpers are left out.
pub(crate) fn running() -> Result<Vec<AppRef>> {
    let own = NSRunningApplication::currentApplication();
    let apps = NSWorkspace::sharedWorkspace().runningApplications();
    Ok(apps
        .iter()
        .filter(|app| {
            app.activationPolicy() == NSApplicationActivationPolicy::Regular && *app != own
        })
        .filter_map(|app| {
            let id = app.bundleIdentifier()?.to_string();
            let name = app
                .localizedName()
                .map_or_else(|| id.clone(), |name| name.to_string());
            Some(AppRef { id, name })
        })
        .collect())
}

pub(crate) fn frontmost() -> Result<Option<AppInfo>> {
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return Ok(None);
    };
    let id = app.bundleIdentifier().map(|id| id.to_string());
    let name = app
        .localizedName()
        .map(|name| name.to_string())
        .or_else(|| id.clone())
        .unwrap_or_default();
    Ok(Some(app_info(name, id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_frontmost_app_without_permission() {
        if let Some(app) = frontmost().expect("frontmost") {
            assert!(!app.name.is_empty());
        }
    }
}
