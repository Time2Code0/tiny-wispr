//! The frontmost application. Which App group it belongs to is decided in
//! `tw_core::groups`.

use std::path::Path;

use tw_core::groups::AppRef;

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

pub(crate) fn app_info(name: String, id: Option<String>) -> AppInfo {
    AppInfo { name, id }
}
