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
        let path = self.path(scope);
        let limited = instructions::limit(text);
        if limited.text.trim().is_empty() {
            match fs::remove_file(&path) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
                _ => return Ok(InstructionsText::default()),
            }
        }
        write_atomic(&path, limited.text.as_bytes())?;
        Ok(limited)
    }

    /// The layers for one Dictation. Only Your instructions so far; the
    /// group and app layers come with their editors.
    pub fn layers(&self) -> InstructionLayers {
        InstructionLayers {
            user: self.read(&InstructionsScope::User).text,
            ..InstructionLayers::default()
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
        assert_eq!(files.layers(), InstructionLayers::default());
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
        assert_eq!(files.layers().user, "- British spelling\n");

        fs::write(dir.join("user.md"), "Never use em dashes.").unwrap();
        assert_eq!(files.layers().user, "Never use em dashes.");

        files.write(&InstructionsScope::User, "  ").unwrap();
        assert!(!dir.join("user.md").exists());
        assert_eq!(files.layers().user, "");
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
        assert_eq!(files.layers().user.len(), 1000);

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
}
