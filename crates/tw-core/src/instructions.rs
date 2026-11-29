//! The user's **Instructions** for Polish: one Markdown file per layer in the
//! data folder's `instructions` folder. The **Default instructions** are not
//! here; they are part of the prompt in `text::polish`.

use serde::{Deserialize, Serialize};

/// Each layer is cut at this many characters.
pub const MAX_CHARS: usize = 1000;

/// Which layer of Instructions a file holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InstructionsScope {
    /// Your instructions, for every Dictation.
    User,
    /// Group instructions, by group id.
    Group { id: String },
    /// App instructions, by app id.
    App { id: String },
}

impl InstructionsScope {
    /// The file's path inside the `instructions` folder. Ids are encoded so
    /// that any id is one file name.
    pub fn file_name(&self) -> String {
        match self {
            Self::User => "user.md".to_owned(),
            Self::Group { id } => format!("groups/{}.md", encode(id)),
            Self::App { id } => format!("apps/{}.md", encode(id)),
        }
    }
}

/// Keeps letters, digits, `-`, `_` and inner dots; every other byte becomes
/// `%XX`, so two ids never share a file and none leaves its folder.
fn encode(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for (i, byte) in id.bytes().enumerate() {
        let keep =
            byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || (byte == b'.' && i > 0);
        if keep {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The app id of an App instructions file named `<stem>.md`, or `None` when
/// the name isn't one [`InstructionsScope::file_name`] makes.
pub fn app_id_from_file_stem(stem: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(stem.len());
    let mut rest = stem.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = tail.get(..2)?;
            let hex = std::str::from_utf8(hex).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

/// One layer's text as Polish uses it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstructionsText {
    pub text: String,
    /// The file was longer than [`MAX_CHARS`] and `text` is its start.
    pub truncated: bool,
}

/// Cuts `text` at [`MAX_CHARS`] characters.
pub fn limit(text: &str) -> InstructionsText {
    match text.char_indices().nth(MAX_CHARS) {
        Some((end, _)) => InstructionsText {
            text: text[..end].to_owned(),
            truncated: true,
        },
        None => InstructionsText {
            text: text.to_owned(),
            truncated: false,
        },
    }
}

/// The user's layers of Instructions for one Dictation, from general to
/// specific: where they disagree, the later one wins.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InstructionLayers {
    /// Your instructions.
    pub user: String,
    /// The App group's instructions.
    pub group: String,
    /// The app's own instructions.
    pub app: String,
}

impl InstructionLayers {
    pub fn is_empty(&self) -> bool {
        [&self.user, &self.group, &self.app]
            .iter()
            .all(|t| t.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_at_the_limit_in_characters() {
        let short = limit("British spelling.");
        assert_eq!(short.text, "British spelling.");
        assert!(!short.truncated);

        let exact = "ä".repeat(1000);
        assert_eq!(limit(&exact).text, exact);
        assert!(!limit(&exact).truncated);

        let long = format!("{}{}", "ä".repeat(1000), "rest");
        let cut = limit(&long);
        assert_eq!(cut.text.chars().count(), 1000);
        assert!(cut.text.chars().all(|c| c == 'ä'));
        assert!(cut.truncated);
    }

    #[test]
    fn each_layer_has_its_own_file() {
        let cases = [
            (InstructionsScope::User, "user.md"),
            (
                InstructionsScope::Group {
                    id: "work-chats".into(),
                },
                "groups/work-chats.md",
            ),
            (
                InstructionsScope::App {
                    id: "com.apple.mail".into(),
                },
                "apps/com.apple.mail.md",
            ),
            (
                InstructionsScope::App {
                    id: "../user".into(),
                },
                "apps/%2E.%2Fuser.md",
            ),
            (
                InstructionsScope::App {
                    id: r"C:\Apps\x.exe".into(),
                },
                "apps/C%3A%5CApps%5Cx.exe.md",
            ),
            (
                InstructionsScope::Group { id: "a b".into() },
                "groups/a%20b.md",
            ),
        ];
        for (scope, file) in cases {
            assert_eq!(scope.file_name(), file, "{scope:?}");
        }
    }

    #[test]
    fn layers_without_text_are_empty() {
        assert!(InstructionLayers::default().is_empty());
        let only_space = InstructionLayers {
            user: " \n".into(),
            ..InstructionLayers::default()
        };
        assert!(only_space.is_empty());
        let group = InstructionLayers {
            group: "Keep it short.".into(),
            ..InstructionLayers::default()
        };
        assert!(!group.is_empty());
    }

    #[test]
    fn scopes_cross_ipc_tagged_by_kind() {
        let json = serde_json::to_string(&InstructionsScope::Group { id: "g".into() }).unwrap();
        assert_eq!(json, r#"{"kind":"group","id":"g"}"#);
        let user: InstructionsScope = serde_json::from_str(r#"{"kind":"user"}"#).unwrap();
        assert_eq!(user, InstructionsScope::User);
    }

    #[test]
    fn an_app_file_name_gives_back_its_id() {
        for id in [
            "com.apple.mail",
            "../user",
            r"C:\Apps\x.exe",
            "visual studio code",
            "日本",
        ] {
            let scope = InstructionsScope::App { id: id.into() };
            let name = scope.file_name();
            let stem = name
                .strip_prefix("apps/")
                .and_then(|n| n.strip_suffix(".md"))
                .unwrap();
            assert_eq!(app_id_from_file_stem(stem).as_deref(), Some(id), "{name}");
        }
        assert_eq!(app_id_from_file_stem("bad%2"), None);
        assert_eq!(app_id_from_file_stem("bad%zz"), None);
        assert_eq!(app_id_from_file_stem("%FF"), None);
    }
}
