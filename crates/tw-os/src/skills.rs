//! Skill names for Developer groups: the folder names in the skill folders
//! and the file names in the command folders. Only names are read, plus a
//! skill's `name:` from the front matter of its `SKILL.md` and the list of
//! installed Claude Code plugins. Nothing leaves the computer.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// At most this many skill names are kept.
pub const MAX_SKILLS: usize = 2_000;
/// Names are read again after this long.
const FRESH_FOR: Duration = Duration::from_secs(30);
/// The most of a `SKILL.md` read to find its front matter.
const FRONT_MATTER_BYTES: u64 = 4_096;

/// The folders skill names come from, the Project's first: its
/// `.claude/skills` and `.claude/commands`, the extra folders from Settings,
/// `~/.claude/skills`, `~/.claude/commands`, `~/.agents/skills`, and the
/// skills and commands of installed plugins. Plugins only in a marketplace
/// are not installed and are left out.
pub fn folders(home: Option<&Path>, project: Option<&Path>, extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(project) = project {
        folders.push(project.join(".claude/skills"));
        folders.push(project.join(".claude/commands"));
    }
    folders.extend(extra.iter().cloned());
    if let Some(home) = home {
        folders.push(home.join(".claude/skills"));
        folders.push(home.join(".claude/commands"));
        folders.push(home.join(".agents/skills"));
        for plugin in installed_plugins(&home.join(".claude/plugins/installed_plugins.json")) {
            folders.push(plugin.join("skills"));
            folders.push(plugin.join("commands"));
        }
    }
    folders
}

/// The install folders in Claude Code's list of installed plugins.
fn installed_plugins(list: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(list) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let Some(plugins) = json.get("plugins").and_then(|p| p.as_object()) else {
        return Vec::new();
    };
    // One install per plugin in older lists, one per scope in newer ones.
    plugins
        .values()
        .flat_map(|entry| match entry {
            serde_json::Value::Array(installs) => installs.iter().collect(),
            install => vec![install],
        })
        .filter_map(|install| install.get("installPath")?.as_str())
        .map(PathBuf::from)
        .collect()
}

/// The skill names in `folders`, each once, in order: a folder is a skill,
/// a `.md` file is a command. Hidden entries are skipped.
pub fn names_in(folders: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut found: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let file_name = entry.file_name().to_str()?.to_owned();
                if file_name.starts_with('.') {
                    return None;
                }
                let path = entry.path();
                if path.is_dir() {
                    Some(front_matter_name(&path.join("SKILL.md")).unwrap_or(file_name))
                } else {
                    let stem = file_name.strip_suffix(".md")?;
                    (!stem.is_empty()).then(|| stem.to_owned())
                }
            })
            .collect();
        found.sort();
        for name in found {
            if names.len() == MAX_SKILLS {
                return names;
            }
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// The `name:` in the front matter at the top of `skill`, when it has one.
fn front_matter_name(skill: &Path) -> Option<String> {
    let mut head = String::new();
    std::fs::File::open(skill)
        .ok()?
        .take(FRONT_MATTER_BYTES)
        .read_to_string(&mut head)
        .ok()?;
    let mut lines = head.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    lines
        .take_while(|line| line.trim() != "---")
        .find_map(|line| line.strip_prefix("name:"))
        .map(|name| name.trim().trim_matches(['"', '\'']).to_owned())
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
        })
}

type Reader = dyn Fn(Option<&Path>, &[PathBuf]) -> Vec<String> + Send + Sync;
type Key = (Option<PathBuf>, Vec<PathBuf>);

/// Skill names per Project, read in the background so a Dictation never
/// waits for them.
#[derive(Clone)]
pub struct Skills {
    read: Arc<Reader>,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    names: HashMap<Key, (Instant, Arc<[String]>)>,
    busy: bool,
}

impl Default for Skills {
    fn default() -> Self {
        Self::new(|project, extra| {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            names_in(&folders(home.as_deref(), project, extra))
        })
    }
}

impl Skills {
    pub fn new(
        read: impl Fn(Option<&Path>, &[PathBuf]) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            read: Arc::new(read),
            state: Arc::default(),
        }
    }

    /// The skill names last read for `project` and `extra` folders, and a
    /// fresh read in the background when they are stale. Until a Project's
    /// names are read, those without it; `None` until the first read is done.
    pub fn names(&self, project: Option<&Path>, extra: &[PathBuf]) -> Option<Arc<[String]>> {
        let key: Key = (project.map(Path::to_path_buf), extra.to_vec());
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let cached = state.names.get(&key).cloned();
        let stale = cached
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() > FRESH_FOR);
        if stale && !state.busy {
            state.busy = true;
            let this = self.clone();
            std::thread::spawn(move || {
                let names: Arc<[String]> = (this.read)(key.0.as_deref(), &key.1).into();
                let mut state = this.state.lock().unwrap_or_else(PoisonError::into_inner);
                state.names.insert(key, (Instant::now(), names));
                state.busy = false;
            });
        }
        cached
            .or_else(|| state.names.get(&(None, extra.to_vec())).cloned())
            .map(|(_, names)| names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("tw-os-skills-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("temp dir");
            Self(dir)
        }

        fn file(&self, relative: &str, text: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            std::fs::write(path, text).expect("file");
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn skills_come_from_every_folder_and_installed_plugins_only() {
        let tmp = TempDir::new("sources");
        let home = tmp.0.join("home");
        let project = tmp.0.join("app");
        let extra = tmp.0.join("extra");
        tmp.file("home/.claude/skills/code-review/SKILL.md", "");
        tmp.file("home/.claude/skills/.hidden/SKILL.md", "");
        tmp.file("home/.agents/skills/tdd/SKILL.md", "");
        tmp.file("home/.claude/commands/standup.md", "");
        tmp.file("app/.claude/skills/release/SKILL.md", "");
        tmp.file("app/.claude/commands/deploy-staging.md", "");
        tmp.file("app/.claude/commands/notes.txt", "");
        tmp.file("extra/my-skill/SKILL.md", "");
        tmp.file("plugins/review/skills/security-review/SKILL.md", "");
        tmp.file("plugins/review/commands/pr.md", "");
        tmp.file(
            "home/.claude/plugins/marketplaces/shop/plugins/unused/skills/not-installed/SKILL.md",
            "",
        );
        let install = tmp.0.join("plugins/review");
        tmp.file(
            "home/.claude/plugins/installed_plugins.json",
            &serde_json::json!({
                "version": 2,
                "plugins": {
                    "review@shop": [{ "scope": "user", "installPath": install }],
                    "gone@shop": [{ "scope": "user", "installPath": tmp.0.join("gone") }],
                }
            })
            .to_string(),
        );
        let names = names_in(&folders(Some(&home), Some(&project), &[extra]));
        assert_eq!(
            names,
            [
                "release",
                "deploy-staging",
                "my-skill",
                "code-review",
                "standup",
                "tdd",
                "security-review",
                "pr"
            ]
        );
        let without_project = names_in(&folders(Some(&home), None, &[]));
        assert!(!without_project.contains(&"release".to_owned()));
    }

    #[test]
    fn a_skill_is_named_by_its_front_matter() {
        let tmp = TempDir::new("front-matter");
        tmp.file(
            "skills/review-helper/SKILL.md",
            "---\ndescription: Reviews code\nname: code-review\n---\n# Name: not this\n",
        );
        tmp.file("skills/plain/SKILL.md", "# Plain\nname: not-front-matter\n");
        tmp.file("skills/odd/SKILL.md", "---\nname: two words\n---\n");
        let names = names_in(&[tmp.0.join("skills")]);
        assert_eq!(names, ["code-review", "odd", "plain"]);
    }

    #[test]
    fn names_are_read_in_the_background_and_cached() {
        let reads = Arc::new(Mutex::new(0));
        let counted = Arc::clone(&reads);
        let skills = Skills::new(move |project, extra| {
            *counted.lock().expect("reads") += 1;
            let mut names = vec![format!("{}", extra.len())];
            names.extend(project.map(|p| p.display().to_string()));
            names
        });
        let project = Path::new("/work/app");
        let mut names = skills.names(Some(project), &[]);
        for _ in 0..200 {
            if names.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            names = skills.names(Some(project), &[]);
        }
        assert_eq!(
            names.as_deref(),
            Some(&["0".to_owned(), "/work/app".to_owned()][..])
        );
        assert_eq!(
            skills
                .names(Some(project), &[])
                .as_deref()
                .map(<[String]>::len),
            Some(2)
        );
        assert_eq!(*reads.lock().expect("reads"), 1, "fresh names are reused");

        let other = Skills::new(|project, _| project.map_or_else(Vec::new, |_| vec!["x".into()]));
        let mut names = other.names(None, &[]);
        for _ in 0..200 {
            if names.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            names = other.names(None, &[]);
        }
        assert_eq!(
            other
                .names(Some(project), &[])
                .as_deref()
                .map(<[String]>::len),
            Some(0),
            "the names without the Project until the Project's are read"
        );
    }
}
