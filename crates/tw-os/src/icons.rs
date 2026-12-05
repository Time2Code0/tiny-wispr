//! App icons for the App group cards, as PNG bytes. Needs no permission.
//! The app caches them per app id.

#[cfg(any(target_os = "linux", test))]
use std::path::{Path, PathBuf};

/// The edge of the icon we ask for, in pixels.
pub const ICON_SIZE: u32 = 64;

/// The icon of the app with this id (macOS bundle id, Windows exe name, X11
/// `WM_CLASS`), or `None` when there is none to find. macOS reads it from
/// the app bundle, Windows from the app's `.exe` and Linux from the app's
/// `.desktop` entry.
pub fn app_icon_png(id: &str) -> Option<Vec<u8>> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    if cfg!(target_os = "macos") {
        return platform_icon(id);
    }
    // A built-in app is listed by its macOS bundle id.
    tw_core::groups::all_ids(id)
        .iter()
        .find_map(|id| platform_icon(id))
}

#[cfg(target_os = "macos")]
fn platform_icon(id: &str) -> Option<Vec<u8>> {
    crate::macos::icons::icon_png(id)
}

#[cfg(target_os = "linux")]
fn platform_icon(id: &str) -> Option<Vec<u8>> {
    let dirs = xdg_data_dirs();
    let path = desktop_icon_path(id, &dirs)?;
    std::fs::read(path).ok()
}

#[cfg(target_os = "windows")]
fn platform_icon(id: &str) -> Option<Vec<u8>> {
    crate::windows::icons::icon_png(&exe_file_name(id))
}

/// The program file a Windows app id names: the id itself when it ends in
/// `.exe`, else the id with `.exe` added.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn exe_file_name(id: &str) -> String {
    if id.to_lowercase().ends_with(".exe") {
        id.to_owned()
    } else {
        format!("{id}.exe")
    }
}

/// An icon's BGRA pixels as RGBA. An icon drawn without alpha (every pixel
/// at 0) takes it from its BGRA `mask` instead, where white is transparent.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn rgba_from_bgra(mut pixels: Vec<u8>, mask: &[u8]) -> Vec<u8> {
    let has_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    for (i, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        px.swap(0, 2);
        if !has_alpha {
            let transparent = mask.get(i * 4).is_some_and(|&m| m != 0);
            px[3] = if transparent { 0 } else { 255 };
        }
    }
    pixels
}

#[cfg(target_os = "linux")]
fn xdg_data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    home.into_iter()
        .chain(system.split(':').map(PathBuf::from))
        .chain([PathBuf::from("/var/lib/flatpak/exports/share")])
        .collect()
}

/// The PNG named by the `Icon=` key of the `.desktop` entry for `wm_class`:
/// the entry named after it, or one whose `StartupWMClass` is it. Looks in
/// the hicolor theme and `pixmaps` under each data dir, largest first up to
/// 256 pixels. SVG icons aren't read.
#[cfg(any(target_os = "linux", test))]
fn desktop_icon_path(wm_class: &str, data_dirs: &[PathBuf]) -> Option<PathBuf> {
    let wanted = wm_class.to_lowercase();
    let icon = data_dirs
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir.join("applications")).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let stem = path.file_stem()?.to_string_lossy().to_lowercase();
            let class = desktop_key(&text, "StartupWMClass").map(str::to_lowercase);
            let matches = stem == wanted
                || stem.rsplit('.').next() == Some(wanted.as_str())
                || class.as_deref() == Some(wanted.as_str());
            matches.then(|| desktop_key(&text, "Icon").map(str::to_owned))?
        })
        .next()?;
    let icon_path = Path::new(&icon);
    if icon_path.is_absolute() {
        return icon_path.is_file().then(|| icon_path.to_path_buf());
    }
    const SIZES: [&str; 6] = ["256x256", "128x128", "96x96", "64x64", "48x48", "32x32"];
    let file = format!("{icon}.png");
    data_dirs.iter().find_map(|dir| {
        SIZES
            .iter()
            .map(|size| {
                dir.join("icons/hicolor")
                    .join(size)
                    .join("apps")
                    .join(&file)
            })
            .chain([dir.join("pixmaps").join(&file)])
            .find(|path| path.is_file())
    })
}

/// The value of `key` in the `[Desktop Entry]` group.
pub(crate) fn desktop_key<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry
            && let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            return Some(value.trim()).filter(|value| !value.is_empty());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tw-os-icons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("applications")).unwrap();
        dir
    }

    fn write(path: PathBuf, text: &str) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn finds_the_icon_of_a_desktop_entry() {
        let dir = data_dir("entry");
        write(
            dir.join("applications/org.gnome.Geary.desktop"),
            "[Desktop Entry]\nName=Geary\nIcon=geary\n[Desktop Action compose]\nIcon=other\n",
        );
        write(
            dir.join("applications/slack.desktop"),
            "[Desktop Entry]\nName=Slack\nStartupWMClass=Slack\nIcon=slack-icon\n",
        );
        write(
            dir.join("applications/notes.desktop"),
            "[Desktop Entry]\nName=Notes\nIcon=/opt/notes/missing.png\n",
        );
        let geary = write(dir.join("icons/hicolor/128x128/apps/geary.png"), "png");
        write(dir.join("icons/hicolor/48x48/apps/geary.png"), "png");
        let slack = write(dir.join("pixmaps/slack-icon.png"), "png");
        let dirs = [dir.clone()];

        assert_eq!(desktop_icon_path("geary", &dirs), Some(geary));
        assert_eq!(desktop_icon_path("Slack", &dirs), Some(slack));
        assert_eq!(desktop_icon_path("notes", &dirs), None);
        assert_eq!(desktop_icon_path("unknown", &dirs), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn windows_icon_pixels_become_rgba() {
        // Two pixels, BGRA: blue half-transparent, red opaque.
        let with_alpha = vec![255, 0, 0, 128, 0, 0, 255, 255];
        assert_eq!(
            rgba_from_bgra(with_alpha, &[0; 8]),
            [0, 0, 255, 128, 255, 0, 0, 255]
        );
        // An icon without alpha takes it from the mask: white is transparent.
        let no_alpha = vec![0, 255, 0, 0, 0, 255, 0, 0];
        let mask = [255, 255, 255, 0, 0, 0, 0, 0];
        assert_eq!(
            rgba_from_bgra(no_alpha, &mask),
            [0, 255, 0, 0, 0, 255, 0, 255]
        );
    }

    #[test]
    fn a_windows_app_id_names_its_exe() {
        assert_eq!(exe_file_name("slack"), "slack.exe");
        assert_eq!(exe_file_name("Code.EXE"), "Code.EXE");
        assert_eq!(exe_file_name("WindowsTerminal.exe"), "WindowsTerminal.exe");
    }

    #[test]
    fn an_empty_id_has_no_icon() {
        assert_eq!(app_icon_png("  "), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_a_bundle_icon_as_png() {
        let png = app_icon_png("com.apple.finder").expect("Finder has an icon");
        assert_eq!(&png[1..4], b"PNG");
        let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        assert!(
            (ICON_SIZE..=ICON_SIZE * 2).contains(&width),
            "{width} px wide"
        );
        assert_eq!(app_icon_png("com.example.not-installed"), None);
    }
}
