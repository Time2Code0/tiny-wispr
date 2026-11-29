//! The frontmost application. Which App group it belongs to is decided in
//! `tw_core::groups`.

use std::path::Path;

use tw_core::groups::{AppRef, app_key};

use super::{AppInfo, Result, platform};

mod file;

/// The app that has keyboard focus: name, id (macOS bundle id, Windows exe
/// name, X11 `WM_CLASS`). Needs no permission. `None` when no
/// app is focused, or on Wayland, which does not tell.
pub fn frontmost() -> Result<Option<AppInfo>> {
    platform::apps::frontmost()
}

/// The id and name of the app in an app file: a macOS `.app` bundle (its
/// bundle id), a Windows `.exe` (its file name), a Linux `.desktop` entry
/// (its `StartupWMClass`, else its program's name) or an executable (its
/// file name). Reads the file only, so it needs no permission.
pub fn from_file(path: &Path) -> Result<AppRef> {
    file::read(path)
}

/// The apps that are running now with a window or a Dock icon, each once,
/// sorted by name, without Tiny Wispr itself. Needs no permission.
/// [`OsError::Unsupported`](crate::OsError::Unsupported) on Wayland, which
/// doesn't list other apps' windows.
pub fn running() -> Result<Vec<AppRef>> {
    platform::apps::running().map(tidy)
}

/// Drops apps without an id, keeps the first of each id and sorts by name.
fn tidy(apps: Vec<AppRef>) -> Vec<AppRef> {
    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<AppRef> = apps
        .into_iter()
        .filter_map(|app| {
            let id = app.id.trim().to_owned();
            let name = app.name.trim();
            let name = if name.is_empty() {
                id.clone()
            } else {
                name.to_owned()
            };
            (!id.is_empty() && seen.insert(app_key(&id))).then_some(AppRef { id, name })
        })
        .collect();
    apps.sort_by_cached_key(|app| app.name.to_lowercase());
    apps
}

pub(crate) fn app_info(name: String, id: Option<String>) -> AppInfo {
    AppInfo { name, id }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str) -> AppRef {
        AppRef {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn open_apps_are_listed_once_by_name() {
        let apps = tidy(vec![
            app("Code.exe", "Code"),
            app("", "No id"),
            app("slack.exe", " slack "),
            app("code.exe", "Code"),
            app("com.apple.Terminal", ""),
        ]);
        assert_eq!(
            apps,
            vec![
                app("Code.exe", "Code"),
                app("com.apple.Terminal", "com.apple.Terminal"),
                app("slack.exe", "slack"),
            ]
        );
    }
}
