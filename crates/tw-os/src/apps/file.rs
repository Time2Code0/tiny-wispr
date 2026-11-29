//! The id and name of an app from its app file. Reads files only, so it
//! needs no permission and works the same on every platform.

use std::path::Path;

use tw_core::groups::AppRef;

use crate::icons::desktop_key;
use crate::{OsError, Result};

pub(crate) fn read(path: &Path) -> Result<AppRef> {
    let not_an_app = || OsError::NotAnApp(file_name(path));
    let app = match extension(path).as_deref() {
        Some("app") => mac_bundle(path),
        Some("exe") => path
            .is_file()
            .then(|| app_ref(Some(&file_name(path)), file_stem(path).as_deref()))
            .flatten(),
        Some("desktop") => desktop_entry(path),
        _ => executable(path),
    };
    app.ok_or_else(not_an_app)
}

fn extension(path: &Path) -> Option<String> {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn file_stem(path: &Path) -> Option<String> {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.trim().is_empty())
}

fn app_ref(id: Option<&str>, name: Option<&str>) -> Option<AppRef> {
    let id = id.map(str::trim).filter(|id| !id.is_empty())?;
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    Some(AppRef {
        id: id.to_owned(),
        name: name.unwrap_or(id).to_owned(),
    })
}

/// A `.app` bundle: its `CFBundleIdentifier`, named by its display name,
/// bundle name or file name. `Info.plist` may be XML or binary.
fn mac_bundle(path: &Path) -> Option<AppRef> {
    let info = plist::Value::from_file(path.join("Contents/Info.plist")).ok()?;
    let info = info.as_dictionary()?;
    let key = |key: &str| info.get(key).and_then(plist::Value::as_string);
    let name = key("CFBundleDisplayName")
        .or_else(|| key("CFBundleName"))
        .map(str::to_owned)
        .or_else(|| file_stem(path));
    app_ref(key("CFBundleIdentifier"), name.as_deref())
}

/// A `.desktop` entry: its `StartupWMClass`, else the name of the program
/// it runs, else its file name (Flatpak entries are named after the app).
fn desktop_entry(path: &Path) -> Option<AppRef> {
    let text = std::fs::read_to_string(path).ok()?;
    let id = desktop_key(&text, "StartupWMClass")
        .map(str::to_owned)
        .or_else(|| desktop_key(&text, "Exec").and_then(exec_program))
        .or_else(|| file_stem(path));
    let name = desktop_key(&text, "Name")
        .map(str::to_owned)
        .or_else(|| file_stem(path));
    app_ref(id.as_deref(), name.as_deref())
}

/// The file name of the program an `Exec=` line runs, skipping `env` and
/// its variables. `None` for Flatpak, whose program is the launcher.
fn exec_program(exec: &str) -> Option<String> {
    let program = exec
        .split_whitespace()
        .map(|word| word.trim_matches(|c| c == '"' || c == '\''))
        .find(|word| {
            !word.contains('=')
                && Path::new(word)
                    .file_name()
                    .is_some_and(|name| name != "env")
        })?;
    let name = Path::new(program)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    (name != "flatpak").then_some(name)
}

/// Any other file that can be run goes by its file name.
#[cfg(unix)]
fn executable(path: &Path) -> Option<AppRef> {
    use std::os::unix::fs::PermissionsExt as _;
    let metadata = std::fs::metadata(path).ok()?;
    let runnable = metadata.is_file() && metadata.permissions().mode() & 0o111 != 0;
    runnable
        .then(|| app_ref(Some(&file_name(path)), Some(&file_name(path))))
        .flatten()
}

/// Windows runs only `.exe` apps, which are read above.
#[cfg(not(unix))]
fn executable(_path: &Path) -> Option<AppRef> {
    None
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tw-os-app-file-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, bytes).expect("write");
    }

    fn app(id: &str, name: &str) -> AppRef {
        AppRef {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    const XML_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>com.tinyspeck.slackmacgap</string>
  <key>CFBundleName</key>
  <string>Slack</string>
</dict>
</plist>"#;

    #[test]
    fn reads_the_bundle_id_and_name_of_a_mac_app() {
        let dir = temp_dir("mac-xml");
        let bundle = dir.join("Slack.app");
        write(&bundle.join("Contents/Info.plist"), XML_PLIST.as_bytes());
        assert_eq!(
            read(&bundle).expect("app"),
            app("com.tinyspeck.slackmacgap", "Slack")
        );
    }

    #[test]
    fn prefers_the_display_name_and_reads_binary_info_plists() {
        let dir = temp_dir("mac-binary");
        let bundle = dir.join("Code.app");
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIdentifier".into(), "com.microsoft.VSCode".into());
        info.insert("CFBundleName".into(), "Code".into());
        info.insert("CFBundleDisplayName".into(), "Visual Studio Code".into());
        std::fs::create_dir_all(bundle.join("Contents")).expect("dir");
        plist::Value::Dictionary(info)
            .to_file_binary(bundle.join("Contents/Info.plist"))
            .expect("plist");
        assert_eq!(
            read(&bundle).expect("app"),
            app("com.microsoft.VSCode", "Visual Studio Code")
        );
    }

    #[test]
    fn a_bundle_without_an_id_is_not_an_app() {
        let dir = temp_dir("mac-no-id");
        let bundle = dir.join("Broken.app");
        write(
            &bundle.join("Contents/Info.plist"),
            XML_PLIST
                .replace("CFBundleIdentifier", "CFBundleVersion")
                .as_bytes(),
        );
        assert!(matches!(read(&bundle), Err(OsError::NotAnApp(name)) if name == "Broken.app"));
        assert!(matches!(
            read(&dir.join("Missing.app")),
            Err(OsError::NotAnApp(_))
        ));
    }

    #[test]
    fn a_windows_app_goes_by_its_exe_name() {
        let dir = temp_dir("exe");
        let exe = dir.join("Notion.exe");
        write(&exe, b"MZ");
        assert_eq!(read(&exe).expect("app"), app("Notion.exe", "Notion"));
    }

    #[test]
    fn a_desktop_entry_goes_by_its_startup_wm_class() {
        let dir = temp_dir("desktop-class");
        let entry = dir.join("code.desktop");
        write(
            &entry,
            b"[Desktop Entry]\nName=Visual Studio Code\nName[de]=Code\nExec=/usr/share/code/code %F\nStartupWMClass=Code\n\n[Desktop Action new-empty-window]\nName=New Empty Window\n",
        );
        assert_eq!(
            read(&entry).expect("app"),
            app("Code", "Visual Studio Code")
        );
    }

    #[test]
    fn a_desktop_entry_without_a_wm_class_goes_by_its_program() {
        let dir = temp_dir("desktop-exec");
        let entry = dir.join("org.mozilla.firefox.desktop");
        write(
            &entry,
            b"[Desktop Entry]\nName=Firefox\nExec=env MOZ_ENABLE_WAYLAND=0 \"/usr/lib/firefox/firefox\" %u\n",
        );
        assert_eq!(read(&entry).expect("app"), app("firefox", "Firefox"));
        let flatpak = dir.join("org.gnome.Calculator.desktop");
        write(
            &flatpak,
            b"[Desktop Entry]\nName=Calculator\nExec=/usr/bin/flatpak run --branch=stable org.gnome.Calculator\n",
        );
        assert_eq!(
            read(&flatpak).expect("app"),
            app("org.gnome.Calculator", "Calculator")
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_executable_goes_by_its_file_name() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = temp_dir("executable");
        let program = dir.join("alacritty");
        write(&program, b"\x7fELF");
        let text = dir.join("notes");
        write(&text, b"hello");
        assert!(matches!(read(&program), Err(OsError::NotAnApp(_))));
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        assert_eq!(read(&program).expect("app"), app("alacritty", "alacritty"));
        assert!(matches!(read(&text), Err(OsError::NotAnApp(name)) if name == "notes"));
    }
}
