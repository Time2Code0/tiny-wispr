//! The Project of the frontmost Developer app and its file names. Only names
//! are read, never contents, and nothing leaves the computer.
//!
//! The folder comes from the working directories of the processes under the
//! app (a terminal's shells, an editor's terminals and language servers),
//! narrowed by the focused window's title when Accessibility is already
//! granted, and for VS Code and Cursor from the folder named in the title.
//! T3 Code runs agents in many folders at once and tells no other app which
//! one is open, so it has no Project.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::AppInfo;

/// At most this many file names are kept per Project.
pub const MAX_FILES: usize = 20_000;
/// Folders deeper than this are not walked.
const MAX_DEPTH: usize = 12;
/// A Project's names are read again after this long.
const FRESH_FOR: Duration = Duration::from_secs(30);
/// `git ls-files` may take this long before the walk is used instead.
const GIT_TIMEOUT: Duration = Duration::from_secs(2);

/// Folders never walked: dependencies, build output, caches.
const SKIPPED: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "vendor",
    "coverage",
    "__pycache__",
    "venv",
    "Pods",
    "DerivedData",
];

/// The Project folder for a working directory: the nearest folder above it
/// with a `.git`, else the folder itself. Never the home folder, a folder
/// above it, or the root.
pub fn root_for(dir: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let too_wide = |d: &Path| d.parent().is_none() || home.is_some_and(|h| h.starts_with(d));
    if too_wide(dir) {
        return None;
    }
    let repo = dir
        .ancestors()
        .take_while(|d| !too_wide(d))
        .find(|d| d.join(".git").exists());
    Some(repo.unwrap_or(dir).to_path_buf())
}

/// The folder a VS Code or Cursor window title names: the last part after
/// " — " or " - ", without the dirty marker and window tags.
pub fn editor_folder_name(title: &str) -> Option<&str> {
    let title = title.trim().trim_start_matches(['●', '•']).trim();
    let last = title
        .rsplit(" — ")
        .next()
        .and_then(|part| part.rsplit(" - ").next())?;
    let last = last.split(" [").next()?.trim();
    let last = last.strip_suffix(" (Workspace)").unwrap_or(last);
    (!last.is_empty()).then_some(last)
}

/// A folder written out in a window title, as terminals show the working
/// directory: an absolute path or one starting with `~`.
pub fn title_folder(title: &str, home: Option<&Path>) -> Option<PathBuf> {
    title
        .split([' ', '\t', ':', '"', '\'', '(', ')', '[', ']', '|'])
        .filter_map(|part| {
            let part = part.trim_end_matches(['/', ',']);
            if let Some(rest) = part.strip_prefix('~') {
                let rest = rest.strip_prefix('/').unwrap_or(rest);
                (rest.is_empty() || part.starts_with("~/")).then(|| home.map(|h| h.join(rest)))?
            } else {
                part.starts_with('/').then(|| PathBuf::from(part))
            }
        })
        .find(|path| path.is_dir())
}

/// Every folder VS Code or Cursor remembers as open, from the
/// `storage.json` in its user data.
pub fn editor_folders(storage_json: &str) -> Vec<PathBuf> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(storage_json) else {
        return Vec::new();
    };
    let mut uris = Vec::new();
    let windows = &value["windowsState"];
    uris.push(&windows["lastActiveWindow"]["folder"]);
    if let Some(open) = windows["openedWindows"].as_array() {
        uris.extend(open.iter().map(|w| &w["folder"]));
    }
    if let Some(backups) = value["backupWorkspaces"]["folders"].as_array() {
        uris.extend(backups.iter().map(|f| &f["folderUri"]));
    }
    let mut folders: Vec<PathBuf> = Vec::new();
    for uri in uris.into_iter().filter_map(serde_json::Value::as_str) {
        if let Some(path) = file_uri_path(uri)
            && !folders.contains(&path)
        {
            folders.push(path);
        }
    }
    folders
}

fn file_uri_path(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file://")?;
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = path
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

/// The one Project among `candidates` (Project folders of the app's
/// processes) the window title points at, or the only one there is.
pub fn pick(candidates: &[PathBuf], title: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(title) = title
        && let Some(dir) = title_folder(title, home)
    {
        return root_for(&dir, home);
    }
    let mut distinct: Vec<&PathBuf> = Vec::new();
    for c in candidates {
        if !distinct.contains(&c) {
            distinct.push(c);
        }
    }
    if let Some(title) = title {
        let named: Vec<&PathBuf> = distinct
            .iter()
            .copied()
            .filter(|c| {
                c.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| title_has_word(title, name))
            })
            .collect();
        if !named.is_empty() {
            distinct = named;
        }
    }
    match distinct.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

fn title_has_word(title: &str, word: &str) -> bool {
    let is_name_char = |c: char| c.is_alphanumeric() || c == '-' || c == '_' || c == '.';
    title
        .split(|c: char| !is_name_char(c))
        .any(|part| part == word)
}

/// The Project's files relative to `root`, `/` between folders: the
/// version-control list when there is one, else a walk that skips hidden,
/// dependency and build folders. At most [`MAX_FILES`].
pub fn file_names(root: &Path) -> Vec<String> {
    if root.join(".git").exists()
        && let Some(files) = git_files(root)
    {
        return files;
    }
    walk(root)
}

fn git_files(root: &Path) -> Option<Vec<String>> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut stdout, &mut out).map(|_| out)
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < GIT_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let out = reader.join().ok()?.ok()?;
    let files: Vec<String> = out
        .split(|&b| b == 0)
        .filter(|name| !name.is_empty())
        .filter_map(|name| std::str::from_utf8(name).ok())
        .take(MAX_FILES)
        .map(str::to_owned)
        .collect();
    Some(files)
}

fn walk(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                if depth < MAX_DEPTH && !SKIPPED.contains(&name) {
                    folders.push((path, depth + 1));
                }
            } else if kind.is_file()
                && let Ok(relative) = path.strip_prefix(root)
                && let Some(relative) = relative.to_str()
            {
                files.push(relative.replace('\\', "/"));
                if files.len() >= MAX_FILES {
                    return files;
                }
            }
        }
    }
    files
}

type Finder = dyn Fn(&AppInfo) -> Option<PathBuf> + Send + Sync;
type Scanner = dyn Fn(&Path) -> Vec<String> + Send + Sync;

/// Each app's Project and each Project's file names, looked up in the
/// background so a Dictation never waits for them.
#[derive(Clone)]
pub struct Projects {
    find: Arc<Finder>,
    scan: Arc<Scanner>,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    by_app: HashMap<String, PathBuf>,
    files: HashMap<PathBuf, (Instant, Arc<[String]>)>,
    busy: bool,
}

impl Default for Projects {
    fn default() -> Self {
        Self::new(find, file_names)
    }
}

impl Projects {
    pub fn new(
        find: impl Fn(&AppInfo) -> Option<PathBuf> + Send + Sync + 'static,
        scan: impl Fn(&Path) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            find: Arc::new(find),
            scan: Arc::new(scan),
            state: Arc::default(),
        }
    }

    /// The file names of the Project `app` was last found in, and a fresh
    /// look in the background. `None` until the first look is done.
    pub fn files(&self, app: &AppInfo) -> Option<Arc<[String]>> {
        let key = app.id.clone().unwrap_or_else(|| app.name.clone());
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let cached = state
            .by_app
            .get(&key)
            .and_then(|root| state.files.get(root))
            .map(|(_, files)| Arc::clone(files));
        if !state.busy {
            state.busy = true;
            let this = self.clone();
            let app = app.clone();
            std::thread::spawn(move || this.look(&key, &app));
        }
        cached
    }

    /// The Project `app` was last found in. Never looks: [`Self::files`] does.
    pub fn root(&self, app: &AppInfo) -> Option<PathBuf> {
        let key = app.id.as_ref().unwrap_or(&app.name);
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.by_app.get(key).cloned()
    }

    fn look(&self, key: &str, app: &AppInfo) {
        let root = (self.find)(app);
        let stale = root.as_ref().is_some_and(|root| {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state
                .files
                .get(root)
                .is_none_or(|(at, _)| at.elapsed() > FRESH_FOR)
        });
        let files: Option<Arc<[String]>> = match &root {
            Some(root) if stale => Some((self.scan)(root).into()),
            _ => None,
        };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match root {
            Some(root) => {
                if let Some(files) = files {
                    state.files.insert(root.clone(), (Instant::now(), files));
                }
                state.by_app.insert(key.to_owned(), root);
            }
            None => {
                state.by_app.remove(key);
            }
        }
        state.busy = false;
    }
}

/// The Project of `app`, when it is a terminal or code editor this can read.
pub fn find(app: &AppInfo) -> Option<PathBuf> {
    crate::platform::project::find(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("tw-os-project-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("temp dir");
            Self(dir)
        }

        fn file(&self, relative: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            std::fs::write(path, "").expect("file");
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_project_is_the_repository_around_the_folder() {
        let tmp = TempDir::new("root");
        tmp.file("app/.git/HEAD");
        tmp.file("loose/a.txt");
        let home = tmp.0.join("home");
        std::fs::create_dir_all(home.join("dev")).expect("home");
        let app = tmp.0.join("app");
        let deep = app.join("src/lib");
        std::fs::create_dir_all(&deep).expect("deep");
        assert_eq!(root_for(&deep, Some(&home)), Some(app.clone()));
        let loose = tmp.0.join("loose");
        assert_eq!(root_for(&loose, Some(&home)), Some(loose.clone()));
        assert_eq!(root_for(&home, Some(&home)), None);
        assert_eq!(root_for(&tmp.0, Some(&home)), None, "above home");
        assert_eq!(root_for(Path::new("/"), None), None);
    }

    #[test]
    fn editor_titles_name_the_folder() {
        let table = [
            ("names.rs — tiny-wispr", Some("tiny-wispr")),
            ("● names.rs — tiny-wispr", Some("tiny-wispr")),
            ("tiny-wispr", Some("tiny-wispr")),
            (
                "lib.rs — tiny-wispr [Extension Development Host]",
                Some("tiny-wispr"),
            ),
            ("Welcome — work (Workspace)", Some("work")),
            ("", None),
        ];
        for (title, want) in table {
            assert_eq!(editor_folder_name(title), want, "{title:?}");
        }
    }

    #[test]
    fn terminal_titles_with_a_path_name_the_folder() {
        let tmp = TempDir::new("title");
        let home = tmp.0.clone();
        std::fs::create_dir_all(home.join("dev/app")).expect("dirs");
        let app = home.join("dev/app");
        assert_eq!(title_folder("~/dev/app", Some(&home)), Some(app.clone()));
        assert_eq!(
            title_folder("amelia@mac: ~/dev/app — zsh", Some(&home)),
            Some(app.clone())
        );
        // Projects are only found on macOS, so titles with a drive letter
        // aren't parsed.
        #[cfg(unix)]
        {
            let absolute = format!("{} — -zsh — 80×24", app.display());
            assert_eq!(title_folder(&absolute, Some(&home)), Some(app));
        }
        assert_eq!(title_folder("app — -zsh — 80×24", Some(&home)), None);
        assert_eq!(title_folder("~/dev/gone", Some(&home)), None);
    }

    #[test]
    fn reads_the_folders_an_editor_has_open() {
        let json = r#"{
            "windowsState": {
                "lastActiveWindow": { "folder": "file:///Users/amelia/dev/tiny-wispr" },
                "openedWindows": [
                    { "folder": "file:///Users/amelia/dev/my%20app" },
                    { "workspace": { "configPath": "file:///x.code-workspace" } }
                ]
            },
            "backupWorkspaces": { "folders": [ { "folderUri": "file:///Users/amelia/dev/tiny-wispr" } ] }
        }"#;
        assert_eq!(
            editor_folders(json),
            [
                PathBuf::from("/Users/amelia/dev/tiny-wispr"),
                PathBuf::from("/Users/amelia/dev/my app"),
            ]
        );
        assert!(editor_folders("not json").is_empty());
    }

    #[test]
    fn the_title_picks_among_several_folders() {
        let a = PathBuf::from("/Users/amelia/dev/tiny-wispr");
        let b = PathBuf::from("/Users/amelia/dev/charts");
        let both = [a.clone(), b.clone(), a.clone()];
        assert_eq!(
            pick(&both, Some("tiny-wispr — -zsh — 80×24"), None),
            Some(a.clone())
        );
        assert_eq!(pick(&both, Some("✳ Fix the tests"), None), None);
        assert_eq!(pick(&both, None, None), None);
        assert_eq!(pick(&[a.clone(), a.clone()], None, None), Some(a));
        assert_eq!(pick(&[], Some("zsh"), None), None);
    }

    #[test]
    fn walks_names_only_and_skips_hidden_and_build_folders() {
        let tmp = TempDir::new("walk");
        for file in [
            "README.md",
            "src/lib/ipcTypes.ts",
            "node_modules/pkg/index.js",
            "target/debug/app",
            ".hidden/secret.txt",
            ".env",
        ] {
            tmp.file(file);
        }
        let mut files = walk(&tmp.0);
        files.sort();
        assert_eq!(files, ["README.md", "src/lib/ipcTypes.ts"]);
    }

    #[test]
    fn a_repository_lists_its_tracked_and_new_files() {
        let tmp = TempDir::new("git");
        let git = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(&tmp.0)
                .args(args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        if !git(&["init", "-q"]) {
            return;
        }
        tmp.file("src/main.rs");
        tmp.file("ignored/big.bin");
        std::fs::write(tmp.0.join(".gitignore"), "ignored/\n").expect("ignore");
        let mut files = file_names(&tmp.0);
        files.sort();
        assert_eq!(files, [".gitignore", "src/main.rs"]);
    }

    #[test]
    fn projects_are_looked_up_in_the_background_and_cached() {
        let scans = Arc::new(Mutex::new(0));
        let counted = Arc::clone(&scans);
        let projects = Projects::new(
            |app| (app.name == "Terminal").then(|| PathBuf::from("/p")),
            move |_| {
                *counted.lock().expect("count") += 1;
                vec!["src/main.rs".to_owned()]
            },
        );
        let terminal = AppInfo {
            name: "Terminal".into(),
            id: Some("com.apple.terminal".into()),
        };
        let settled = |projects: &Projects| {
            for _ in 0..200 {
                if !projects.state.lock().expect("state").busy {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("lookup never finished");
        };
        assert_eq!(projects.files(&terminal), None, "first look not done");
        settled(&projects);
        let files = projects.files(&terminal).expect("cached");
        assert_eq!(&*files, ["src/main.rs"]);
        assert_eq!(projects.root(&terminal), Some(PathBuf::from("/p")));
        settled(&projects);
        assert_eq!(*scans.lock().expect("count"), 1, "fresh names are reused");
        let other = AppInfo {
            name: "Notes".into(),
            id: None,
        };
        assert_eq!(projects.files(&other), None);
    }
}
