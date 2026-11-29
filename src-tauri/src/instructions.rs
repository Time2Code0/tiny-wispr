//! The Instructions files in the data folder's `instructions` folder. They
//! are read from disk every time, so edits made in another editor apply to
//! the next Dictation.

use std::fs;
use std::io;
use std::path::PathBuf;

use tw_core::instructions::{self, InstructionLayers, InstructionsScope, InstructionsText};

use crate::store::write_atomic;

pub struct InstructionsFiles {
    dir: PathBuf,
}

impl InstructionsFiles {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, scope: &InstructionsScope) -> PathBuf {
        self.dir.join(scope.file_name())
    }

    /// The layer's text, cut at the limit. A missing or unreadable file is
    /// an empty layer.
    pub fn read(&self, scope: &InstructionsScope) -> InstructionsText {
        match fs::read(self.path(scope)) {
            Ok(bytes) => instructions::limit(&String::from_utf8_lossy(&bytes)),
            Err(err) => {
                if err.kind() != io::ErrorKind::NotFound {
                    tracing::warn!(%err, ?scope, "couldn't read instructions");
                }
                InstructionsText::default()
            }
        }
    }

    /// Saves the layer, cut at the limit. Empty text removes the file.
    pub fn write(&self, scope: &InstructionsScope, text: &str) -> io::Result<InstructionsText> {
        let limited = instructions::limit(text);
        if limited.text.trim().is_empty() {
            self.remove(scope)?;
            return Ok(InstructionsText::default());
        }
        write_atomic(&self.path(scope), limited.text.as_bytes())?;
        Ok(limited)
    }

    /// Removes the layer's file, as when its group is deleted.
    pub fn remove(&self, scope: &InstructionsScope) -> io::Result<()> {
        match fs::remove_file(self.path(scope)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }

    /// The ids of the apps that have App instructions, sorted.
    pub fn app_ids(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.dir.join("apps")) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name();
                let id = instructions::app_id_from_file_stem(name.to_str()?.strip_suffix(".md")?)?;
                let text = self.read(&InstructionsScope::App { id: id.clone() }).text;
                (!text.trim().is_empty()).then_some(id)
            })
            .collect();
        ids.sort();
        ids
    }

    /// The layers for one Dictation into an app of group `group_id`. The app
    /// layer is found by the app's own id, so it follows the app to any
    /// group.
    pub fn layers(&self, group_id: &str, app_id: Option<&str>) -> InstructionLayers {
        let read = |scope: InstructionsScope| self.read(&scope).text;
        InstructionLayers {
            user: read(InstructionsScope::User),
            group: read(InstructionsScope::Group {
                id: group_id.to_owned(),
            }),
            app: app_id
                .map(|id| read(InstructionsScope::App { id: id.to_owned() }))
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::temp_dir;

    #[test]
    fn a_missing_file_is_an_empty_layer() {
        let files = InstructionsFiles::new(temp_dir("instructions-missing"));
        assert_eq!(
            files.read(&InstructionsScope::User),
            InstructionsText::default()
        );
        assert_eq!(files.layers("other", None), InstructionLayers::default());
    }

    #[test]
    fn written_text_is_a_plain_markdown_file_read_back_every_time() {
        let dir = temp_dir("instructions-write");
        let files = InstructionsFiles::new(dir.clone());
        files
            .write(&InstructionsScope::User, "- British spelling\n")
            .unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("user.md")).unwrap(),
            "- British spelling\n"
        );
        assert_eq!(files.layers("other", None).user, "- British spelling\n");

        fs::write(dir.join("user.md"), "Never use em dashes.").unwrap();
        assert_eq!(files.layers("other", None).user, "Never use em dashes.");

        files.write(&InstructionsScope::User, "  ").unwrap();
        assert!(!dir.join("user.md").exists());
        assert_eq!(files.layers("other", None).user, "");
    }

    #[test]
    fn a_long_file_is_cut_at_the_limit_and_flagged() {
        let dir = temp_dir("instructions-long");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("user.md"), "a".repeat(1200)).unwrap();
        let files = InstructionsFiles::new(dir.clone());
        let read = files.read(&InstructionsScope::User);
        assert_eq!(read.text.len(), 1000);
        assert!(read.truncated);
        assert_eq!(files.layers("other", None).user.len(), 1000);

        let written = files
            .write(&InstructionsScope::User, &"b".repeat(1001))
            .unwrap();
        assert_eq!(written.text.len(), 1000);
        assert_eq!(fs::read_to_string(dir.join("user.md")).unwrap().len(), 1000);
    }

    #[test]
    fn group_and_app_layers_have_their_own_files() {
        let dir = temp_dir("instructions-scopes");
        let files = InstructionsFiles::new(dir.clone());
        let app = InstructionsScope::App {
            id: "com.apple.mail".into(),
        };
        files.write(&app, "Sign off with Cheers.").unwrap();
        assert!(dir.join("apps/com.apple.mail.md").is_file());
        assert_eq!(files.read(&app).text, "Sign off with Cheers.");
        assert_eq!(files.read(&InstructionsScope::User).text, "");
    }

    #[test]
    fn a_dictation_reads_the_users_its_groups_and_its_apps_layers() {
        let files = InstructionsFiles::new(temp_dir("instructions-layers"));
        let group = |id: &str| InstructionsScope::Group { id: id.into() };
        let app = InstructionsScope::App {
            id: "com.apple.mail".into(),
        };
        files
            .write(&InstructionsScope::User, "British spelling.")
            .unwrap();
        files.write(&group("email"), "Keep it short.").unwrap();
        files
            .write(&group("work-messages"), "No greetings.")
            .unwrap();
        files.write(&app, "Sign off with Cheers.").unwrap();

        let in_email = files.layers("email", Some("com.apple.mail"));
        assert_eq!(
            in_email,
            InstructionLayers {
                user: "British spelling.".into(),
                group: "Keep it short.".into(),
                app: "Sign off with Cheers.".into(),
            }
        );
        let moved = files.layers("work-messages", Some("com.apple.mail"));
        assert_eq!(moved.group, "No greetings.");
        assert_eq!(moved.app, "Sign off with Cheers.");
        let other_app = files.layers("email", Some("com.apple.notes"));
        assert_eq!(other_app.app, "");
        assert_eq!(files.layers("email", None).app, "");
    }

    #[test]
    fn removing_a_layer_deletes_its_file() {
        let dir = temp_dir("instructions-remove");
        let files = InstructionsFiles::new(dir.clone());
        let group = InstructionsScope::Group {
            id: "drafts".into(),
        };
        files.write(&group, "Write in full sentences.").unwrap();
        files.remove(&group).unwrap();
        assert!(!dir.join("groups/drafts.md").exists());
        assert_eq!(files.layers("drafts", None).group, "");
        files.remove(&group).unwrap();
    }

    #[test]
    fn the_apps_with_instructions_are_listed_by_id() {
        let dir = temp_dir("instructions-apps");
        let files = InstructionsFiles::new(dir.clone());
        assert!(files.app_ids().is_empty());
        for id in ["com.apple.mail", "visual studio code"] {
            files
                .write(&InstructionsScope::App { id: id.into() }, "Short.")
                .unwrap();
        }
        fs::write(dir.join("apps/empty.md"), " \n").unwrap();
        fs::write(dir.join("apps/notes.txt"), "Not a layer.").unwrap();
        assert_eq!(
            files.app_ids(),
            vec!["com.apple.mail", "visual studio code"]
        );
    }
}
