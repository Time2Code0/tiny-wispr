//! The frontmost app's Project on macOS: working directories from libproc
//! (no permission for this user's own processes) and the focused window's
//! title through Accessibility, read only when it is already granted.

use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};

use objc2_app_kit::NSWorkspace;

use super::ffi::{AXIsProcessTrusted, AXUIElementSetMessagingTimeout, Owned};
use super::focus::{attribute, string};
use crate::AppInfo;
use crate::project::{editor_folder_name, editor_folders, pick, root_for};

const PROC_PIDTBSDINFO: i32 = 3;
const PROC_PIDVNODEPATHINFO: i32 = 9;
/// `struct proc_bsdinfo`: `pbi_ppid` and `pbi_comm` offsets, and its size.
const BSDINFO_PPID: usize = 16;
const BSDINFO_COMM: usize = 48;
const BSDINFO_SIZE: usize = 136;
/// `struct proc_vnodepathinfo`: the working directory's path follows a
/// `struct vnode_info`.
const VNODEPATHINFO_CDIR_PATH: usize = 152;
const VNODEPATHINFO_SIZE: usize = 2352;
const MAX_PIDS: usize = 8192;
/// Seconds the app may take to tell its window title.
const TIMEOUT: f32 = 0.25;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> *const c_void;
}

unsafe extern "C" {
    fn proc_listallpids(buffer: *mut c_void, buffersize: i32) -> i32;
    fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buffer: *mut c_void, buffersize: i32) -> i32;
}

/// Code editors built on VS Code, and their folder in Application Support.
const EDITORS: &[(&str, &str)] = &[
    ("com.microsoft.vscode", "Code"),
    ("com.microsoft.vscodeinsiders", "Code - Insiders"),
    ("com.todesktop.230313mzl4w4u92", "Cursor"),
    ("com.exafunction.windsurf", "Windsurf"),
];

pub(crate) fn find(app: &AppInfo) -> Option<PathBuf> {
    let id = app.id.as_deref()?.to_lowercase();
    let editor = EDITORS.iter().find(|(e, _)| *e == id).map(|(_, dir)| *dir);
    if editor.is_none() && !tw_core::groups::is_terminal(Some(&id)) {
        return None;
    }
    let running = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let same = running
        .bundleIdentifier()
        .is_some_and(|b| b.to_string().to_lowercase() == id);
    if !same {
        return None;
    }
    // SAFETY: `processIdentifier` takes no arguments and returns a pid_t.
    let pid: i32 = unsafe { objc2::msg_send![&*running, processIdentifier] };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let home = home.as_deref();
    let title = window_title(pid);
    let mut roots = vec![pid];
    if id == "com.googlecode.iterm2" {
        // iTerm2's sessions run under its server processes, not under it.
        roots.extend(
            processes()
                .iter()
                .filter(|p| p.comm.starts_with("iTermServer"))
                .map(|p| p.pid),
        );
    }
    let candidates: Vec<PathBuf> = descendants(&roots)
        .into_iter()
        .filter_map(cwd)
        .filter_map(|dir| root_for(&dir, home))
        .collect();
    match editor {
        Some(dir) => editor_project(dir, title.as_deref(), &candidates, home),
        None => pick(&candidates, title.as_deref(), home),
    }
}

/// The folder an editor window shows: one of its processes' folders with
/// that name, else the open folder it remembers with that name.
fn editor_project(
    support_dir: &str,
    title: Option<&str>,
    candidates: &[PathBuf],
    home: Option<&Path>,
) -> Option<PathBuf> {
    let Some(name) = title.and_then(editor_folder_name) else {
        return pick(candidates, None, home);
    };
    let named = |dirs: &[PathBuf]| -> Option<PathBuf> {
        let mut found: Vec<&PathBuf> = dirs
            .iter()
            .filter(|d| d.file_name().and_then(|n| n.to_str()) == Some(name))
            .collect();
        found.dedup();
        match found.as_slice() {
            [only] => Some((*only).clone()),
            _ => None,
        }
    };
    if let Some(found) = named(candidates) {
        return Some(found);
    }
    let storage = home?
        .join("Library/Application Support")
        .join(support_dir)
        .join("User/globalStorage/storage.json");
    let json = std::fs::read_to_string(storage).ok()?;
    let folder = named(&editor_folders(&json))?;
    root_for(&folder, home)
}

fn window_title(pid: i32) -> Option<String> {
    // SAFETY: plain query; it never shows the permission prompt.
    if !unsafe { AXIsProcessTrusted() } {
        return None;
    }
    // SAFETY: returns a +1 reference or null.
    let app = Owned::new(unsafe { AXUIElementCreateApplication(pid) })?;
    // SAFETY: `app` is a live AXUIElement.
    unsafe { AXUIElementSetMessagingTimeout(app.0, TIMEOUT) };
    let window = attribute(&app, "AXFocusedWindow")?;
    attribute(&window, "AXTitle").and_then(|t| string(&t))
}

struct Process {
    pid: i32,
    ppid: i32,
    comm: String,
}

fn processes() -> Vec<Process> {
    let mut pids = vec![0_i32; MAX_PIDS];
    let size = i32::try_from(MAX_PIDS * size_of::<i32>()).unwrap_or(i32::MAX);
    // SAFETY: `pids` has room for `size` bytes.
    let count = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), size) };
    pids.truncate(usize::try_from(count).unwrap_or_default().min(MAX_PIDS));
    pids.into_iter()
        .filter(|&pid| pid > 0)
        .filter_map(|pid| {
            let info = pid_info(pid, PROC_PIDTBSDINFO, BSDINFO_SIZE)?;
            let ppid = u32::from_ne_bytes(info[BSDINFO_PPID..BSDINFO_PPID + 4].try_into().ok()?);
            let comm = c_string(&info[BSDINFO_COMM..BSDINFO_COMM + 16]);
            Some(Process {
                pid,
                ppid: i32::try_from(ppid).ok()?,
                comm,
            })
        })
        .collect()
}

/// Every process under `roots`, the roots not included.
fn descendants(roots: &[i32]) -> Vec<i32> {
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    for p in processes() {
        children.entry(p.ppid).or_default().push(p.pid);
    }
    let mut out = Vec::new();
    let mut queue: Vec<i32> = roots.to_vec();
    while let Some(pid) = queue.pop() {
        for &child in children.get(&pid).into_iter().flatten() {
            if !out.contains(&child) && !roots.contains(&child) {
                out.push(child);
                queue.push(child);
            }
        }
    }
    out
}

fn cwd(pid: i32) -> Option<PathBuf> {
    let info = pid_info(pid, PROC_PIDVNODEPATHINFO, VNODEPATHINFO_SIZE)?;
    let path = c_string(&info[VNODEPATHINFO_CDIR_PATH..VNODEPATHINFO_CDIR_PATH + 1024]);
    (path.starts_with('/') && path != "/").then(|| PathBuf::from(path))
}

fn pid_info(pid: i32, flavor: i32, size: usize) -> Option<Vec<u8>> {
    let mut buffer = vec![0_u8; size];
    let len = i32::try_from(size).ok()?;
    // SAFETY: `buffer` has room for `len` bytes.
    let read = unsafe { proc_pidinfo(pid, flavor, 0, buffer.as_mut_ptr().cast(), len) };
    (read == len).then_some(buffer)
}

fn c_string(bytes: &[u8]) -> String {
    CStr::from_bytes_until_nul(bytes)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_working_directory_of_a_child_process() {
        let dir = std::env::temp_dir().join(format!("tw-os-cwd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let mut child = std::process::Command::new("sleep")
            .arg("5")
            .current_dir(&dir)
            .spawn()
            .expect("sleep");
        let me = i32::try_from(std::process::id()).expect("pid");
        let child_pid = i32::try_from(child.id()).expect("pid");
        let found = descendants(&[me]);
        let cwd = cwd(child_pid).and_then(|c| c.canonicalize().ok());
        let expected = dir.canonicalize().ok();
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(found.contains(&child_pid), "child is a descendant");
        assert_eq!(cwd, expected);
    }

    #[test]
    fn apps_that_are_not_terminals_or_editors_have_no_project() {
        let notes = AppInfo {
            name: "Notes".into(),
            id: Some("com.apple.notes".into()),
        };
        assert_eq!(find(&notes), None);
        let t3 = AppInfo {
            name: "T3 Code".into(),
            id: Some("com.t3tools.t3code".into()),
        };
        assert_eq!(find(&t3), None);
    }
}
