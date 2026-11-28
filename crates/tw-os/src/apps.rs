//! The frontmost application. Which App group it belongs to is decided in
//! `tw_core::groups`.

use super::{AppInfo, Result, platform};

/// The app that has keyboard focus: name, id (macOS bundle id, Windows exe
/// name, X11 `WM_CLASS`). Needs no permission. `None` when no
/// app is focused, or on Wayland, which does not tell.
pub fn frontmost() -> Result<Option<AppInfo>> {
    platform::apps::frontmost()
}

pub(crate) fn app_info(name: String, id: Option<String>) -> AppInfo {
    AppInfo { name, id }
}
