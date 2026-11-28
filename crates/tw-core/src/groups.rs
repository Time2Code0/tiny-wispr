//! App groups: which apps share a Style and Group type.
//!
//! The built-in groups and their apps live in code. Settings only hold the
//! user's differences from them ([`AppGroupChanges`]), so an update that
//! teaches Tiny Wispr a new app still puts it in its default group.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::text::WritingStyle;

pub const PERSONAL_MESSAGES_ID: &str = "personal-messages";
pub const WORK_MESSAGES_ID: &str = "work-messages";
pub const EMAIL_ID: &str = "email";
pub const DEVELOPER_TOOLS_ID: &str = "developer-tools";
/// Reserved: the group for every app that is in no other group.
pub const OTHER_GROUP_ID: &str = "other";

/// The built-in text rules a group follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupType {
    Messages,
    Email,
    Writing,
    Developer,
}

impl GroupType {
    pub const ALL: [Self; 4] = [Self::Messages, Self::Email, Self::Writing, Self::Developer];
}

/// An app by its platform id (macOS bundle id, Windows exe name, X11
/// `WM_CLASS`) and display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRef {
    pub id: String,
    pub name: String,
}

/// A group as the user sees it: the built-in defaults with their changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppGroup {
    pub id: String,
    pub name: String,
    pub group_type: GroupType,
    pub style: WritingStyle,
    /// Empty for Other, which catches every app that is in no group.
    pub apps: Vec<AppRef>,
    pub built_in: bool,
}

/// The user's changes to one group's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<WritingStyle>,
}

/// The user's differences from the built-in groups, by group id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppGroupChanges {
    pub groups: BTreeMap<String, GroupChange>,
}

/// Argument of `update_app_group`: the fields to change, absent ones are
/// left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppGroupUpdate {
    pub style: Option<WritingStyle>,
}

/// The style per fixed category, as settings stored it before App groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LegacyStyles {
    pub personal: WritingStyle,
    pub work: WritingStyle,
    pub email: WritingStyle,
    pub other: WritingStyle,
}

/// Why a group change can't be saved. The messages are interface copy.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GroupError {
    #[error("That group no longer exists")]
    NotFound,
}

struct BuiltInGroup {
    id: &'static str,
    name: &'static str,
    group_type: GroupType,
    style: WritingStyle,
}

const BUILT_IN_GROUPS: [BuiltInGroup; 5] = [
    BuiltInGroup {
        id: PERSONAL_MESSAGES_ID,
        name: "Personal messages",
        group_type: GroupType::Messages,
        style: WritingStyle::Formal,
    },
    BuiltInGroup {
        id: WORK_MESSAGES_ID,
        name: "Work messages",
        group_type: GroupType::Messages,
        style: WritingStyle::Formal,
    },
    BuiltInGroup {
        id: EMAIL_ID,
        name: "Email",
        group_type: GroupType::Email,
        style: WritingStyle::Formal,
    },
    BuiltInGroup {
        id: DEVELOPER_TOOLS_ID,
        name: "Developer tools",
        group_type: GroupType::Developer,
        style: WritingStyle::Formal,
    },
    BuiltInGroup {
        id: OTHER_GROUP_ID,
        name: "Other",
        group_type: GroupType::Writing,
        style: WritingStyle::Formal,
    },
];

/// A known app: its display name and every id it goes by on each OS,
/// lowercased (macOS bundle ids, Windows exe names without `.exe`, X11
/// `WM_CLASS` names). The first id is the one shown as its [`AppRef`].
struct BuiltInApp {
    group: &'static str,
    name: &'static str,
    ids: &'static [&'static str],
}

const fn app(group: &'static str, name: &'static str, ids: &'static [&'static str]) -> BuiltInApp {
    BuiltInApp { group, name, ids }
}

const P: &str = PERSONAL_MESSAGES_ID;
const W: &str = WORK_MESSAGES_ID;
const E: &str = EMAIL_ID;
const D: &str = DEVELOPER_TOOLS_ID;

const BUILT_IN_APPS: &[BuiltInApp] = &[
    app(P, "Messages", &["com.apple.mobilesms", "com.apple.ichat"]),
    app(
        P,
        "WhatsApp",
        &[
            "net.whatsapp.whatsapp",
            "desktop.whatsapp",
            "whatsapp",
            "whatsapp.root",
        ],
    ),
    app(
        P,
        "Telegram",
        &[
            "ru.keepcoder.telegram",
            "org.telegram.desktop",
            "com.tdesktop.telegram",
            "telegram",
            "telegram-desktop",
            "telegramdesktop",
        ],
    ),
    app(
        P,
        "Signal",
        &[
            "org.whispersystems.signal-desktop",
            "signal",
            "signal desktop",
        ],
    ),
    app(P, "Discord", &["com.hnc.discord", "discord"]),
    app(P, "Messenger", &["com.facebook.archon", "messenger"]),
    app(P, "LINE", &["jp.naver.line.mac", "line"]),
    app(P, "Viber", &["com.viber.osx", "viber"]),
    app(P, "Element", &["im.riot.app", "element"]),
    app(P, "Skype", &["com.skype.skype", "skype"]),
    app(W, "Slack", &["com.tinyspeck.slackmacgap", "slack"]),
    app(
        W,
        "Microsoft Teams",
        &[
            "com.microsoft.teams2",
            "com.microsoft.teams",
            "ms-teams",
            "teams",
            "microsoft teams",
        ],
    ),
    app(W, "Mattermost", &["com.mattermost.desktop", "mattermost"]),
    app(W, "Zulip", &["com.electron.zulip", "zulip"]),
    app(W, "Rocket.Chat", &["chat.rocket", "rocket.chat"]),
    app(W, "Zoom", &["us.zoom.xos", "zoom"]),
    app(W, "Google Chat", &["com.google.chat"]),
    app(
        W,
        "Webex",
        &["com.webex.meetingmanager", "cisco webex meetings"],
    ),
    app(E, "Mail", &["com.apple.mail"]),
    app(E, "Outlook", &["com.microsoft.outlook", "outlook", "olk"]),
    app(
        E,
        "Spark",
        &["com.readdle.smartemail-mac", "com.readdle.spark", "spark"],
    ),
    app(E, "Superhuman", &["com.superhuman.electron", "superhuman"]),
    app(E, "Mimestream", &["com.mimestream.mimestream"]),
    app(
        E,
        "Thunderbird",
        &["org.mozilla.thunderbird", "thunderbird"],
    ),
    app(
        E,
        "Airmail",
        &["com.airmailapp.airmail5", "it.bloop.airmail2"],
    ),
    app(E, "MailMate", &["com.freron.mailmate"]),
    app(E, "Canary Mail", &["com.canarymail.mac"]),
    app(E, "Gmail", &["com.google.gmail"]),
    app(E, "HEY", &["com.basecamp.hey", "hey"]),
    app(E, "Evolution", &["evolution"]),
    app(E, "Geary", &["geary"]),
    app(E, "Mailspring", &["mailspring"]),
    app(D, "Visual Studio Code", &["com.microsoft.vscode", "code"]),
    app(
        D,
        "Visual Studio Code Insiders",
        &["com.microsoft.vscodeinsiders", "code - insiders"],
    ),
    app(D, "Cursor", &["com.todesktop.230313mzl4w4u92", "cursor"]),
    app(D, "Zed", &["dev.zed.zed", "zed"]),
    app(D, "Xcode", &["com.apple.dt.xcode"]),
    app(
        D,
        "IntelliJ IDEA",
        &["com.jetbrains.intellij", "idea64", "jetbrains-idea"],
    ),
    app(D, "PyCharm", &["com.jetbrains.pycharm", "pycharm64"]),
    app(D, "WebStorm", &["com.jetbrains.webstorm", "webstorm64"]),
    app(D, "GoLand", &["com.jetbrains.goland"]),
    app(D, "RustRover", &["com.jetbrains.rustrover"]),
    app(D, "CLion", &["com.jetbrains.clion"]),
    app(D, "Sublime Text", &["com.sublimetext.4", "sublime_text"]),
    app(D, "Windsurf", &["com.exafunction.windsurf", "windsurf"]),
    app(D, "Terminal", &["com.apple.terminal"]),
    app(D, "iTerm2", &["com.googlecode.iterm2"]),
    app(D, "Warp", &["dev.warp.warp-stable", "warp"]),
    app(D, "Ghostty", &["com.mitchellh.ghostty", "ghostty"]),
    app(D, "kitty", &["net.kovidgoyal.kitty", "kitty"]),
    app(D, "Alacritty", &["io.alacritty", "alacritty"]),
    app(D, "Windows Terminal", &["windowsterminal"]),
    app(D, "GNOME Terminal", &["gnome-terminal-server"]),
    app(D, "Konsole", &["konsole"]),
];

impl AppGroupChanges {
    pub fn update(&mut self, id: &str, update: AppGroupUpdate) -> Result<(), GroupError> {
        built_in_group(id).ok_or(GroupError::NotFound)?;
        if let Some(style) = update.style {
            self.set_style(id, style)?;
        }
        Ok(())
    }

    /// Changes the Style of group `id`. Every Style is allowed in every group.
    pub fn set_style(&mut self, id: &str, style: WritingStyle) -> Result<(), GroupError> {
        let built_in = built_in_group(id).ok_or(GroupError::NotFound)?;
        let change = self.groups.entry(id.to_owned()).or_default();
        change.style = (style != built_in.style).then_some(style);
        if *change == GroupChange::default() {
            self.groups.remove(id);
        }
        Ok(())
    }

    /// Writes the styles from before App groups into the matching groups,
    /// unless the user has changed that group since. Developer tools takes
    /// Other's style, which code editors and terminals used before.
    pub fn adopt_legacy_styles(&mut self, styles: LegacyStyles) {
        let pairs = [
            (PERSONAL_MESSAGES_ID, styles.personal),
            (WORK_MESSAGES_ID, styles.work),
            (EMAIL_ID, styles.email),
            (DEVELOPER_TOOLS_ID, styles.other),
            (OTHER_GROUP_ID, styles.other),
        ];
        for (id, style) in pairs {
            if !self.groups.contains_key(id) {
                // Built-in ids always exist.
                let _ = self.set_style(id, style);
            }
        }
    }
}

fn built_in_group(id: &str) -> Option<&'static BuiltInGroup> {
    BUILT_IN_GROUPS.iter().find(|g| g.id == id)
}

fn resolve(group: &BuiltInGroup, changes: &AppGroupChanges) -> AppGroup {
    let change = changes.groups.get(group.id).copied().unwrap_or_default();
    AppGroup {
        id: group.id.to_owned(),
        name: group.name.to_owned(),
        group_type: group.group_type,
        style: change.style.unwrap_or(group.style),
        apps: BUILT_IN_APPS
            .iter()
            .filter(|app| app.group == group.id)
            .map(|app| AppRef {
                id: app.ids[0].to_owned(),
                name: app.name.to_owned(),
            })
            .collect(),
        built_in: true,
    }
}

/// Every group in display order; Other comes last.
pub fn app_groups(changes: &AppGroupChanges) -> Vec<AppGroup> {
    BUILT_IN_GROUPS
        .iter()
        .map(|group| resolve(group, changes))
        .collect()
}

/// Group `id`, or Other when there is no such group.
pub fn group_by_id(id: &str, changes: &AppGroupChanges) -> AppGroup {
    let group = built_in_group(id).unwrap_or(&BUILT_IN_GROUPS[BUILT_IN_GROUPS.len() - 1]);
    resolve(group, changes)
}

/// The group of an app by its platform id, falling back to its display
/// name, then to Other.
pub fn group_for_app(id: Option<&str>, name: &str, changes: &AppGroupChanges) -> AppGroup {
    let lookup = |key: &str| {
        let key = key.trim().to_lowercase();
        let key = key.strip_suffix(".exe").unwrap_or(&key);
        BUILT_IN_APPS
            .iter()
            .find(|app| app.ids.contains(&key))
            .map(|app| app.group)
    };
    let group = id
        .and_then(lookup)
        .or_else(|| lookup(name))
        .unwrap_or(OTHER_GROUP_ID);
    group_by_id(group, changes)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn apps_resolve_to_their_group_on_every_os() {
        let none = AppGroupChanges::default();
        let cases: &[(Option<&str>, &str, &str)] = &[
            (
                Some("com.apple.MobileSMS"),
                "Messages",
                PERSONAL_MESSAGES_ID,
            ),
            (Some("com.tinyspeck.slackmacgap"), "Slack", WORK_MESSAGES_ID),
            (Some("Teams.exe"), "Microsoft Teams", WORK_MESSAGES_ID),
            (Some("com.apple.mail"), "Mail", EMAIL_ID),
            (Some("thunderbird"), "Thunderbird", EMAIL_ID),
            (Some("telegram-desktop"), "Telegram", PERSONAL_MESSAGES_ID),
            (Some("com.microsoft.VSCode"), "Code", DEVELOPER_TOOLS_ID),
            (Some("com.mitchellh.ghostty"), "Ghostty", DEVELOPER_TOOLS_ID),
            (Some("WindowsTerminal.exe"), "Terminal", DEVELOPER_TOOLS_ID),
            (Some("com.apple.Notes"), "Notes", OTHER_GROUP_ID),
            (Some("firefox"), "Firefox", OTHER_GROUP_ID),
            // Unknown id: the display name decides.
            (Some("com.example.unknown"), "Outlook", EMAIL_ID),
            (None, "WhatsApp", PERSONAL_MESSAGES_ID),
            (None, "Some App", OTHER_GROUP_ID),
            (None, "", OTHER_GROUP_ID),
        ];
        for (id, name, expected) in cases {
            assert_eq!(
                group_for_app(*id, name, &none).id,
                *expected,
                "{id:?} / {name}"
            );
        }
    }

    #[test]
    fn built_in_groups() {
        let groups = app_groups(&AppGroupChanges::default());
        let summary: Vec<(&str, &str, GroupType, WritingStyle)> = groups
            .iter()
            .map(|g| (g.id.as_str(), g.name.as_str(), g.group_type, g.style))
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "personal-messages",
                    "Personal messages",
                    GroupType::Messages,
                    WritingStyle::Formal
                ),
                (
                    "work-messages",
                    "Work messages",
                    GroupType::Messages,
                    WritingStyle::Formal
                ),
                ("email", "Email", GroupType::Email, WritingStyle::Formal),
                (
                    "developer-tools",
                    "Developer tools",
                    GroupType::Developer,
                    WritingStyle::Formal
                ),
                ("other", "Other", GroupType::Writing, WritingStyle::Formal),
            ]
        );
        assert!(groups.iter().all(|g| g.built_in));
        let other = groups.last().unwrap();
        assert!(other.apps.is_empty(), "Other has no app list");
        let slack = AppRef {
            id: "com.tinyspeck.slackmacgap".to_owned(),
            name: "Slack".to_owned(),
        };
        assert!(groups[1].apps.contains(&slack));
    }

    #[test]
    fn every_style_in_every_group() {
        use WritingStyle::{Casual, Excited, Formal, VeryCasual};
        for group in app_groups(&AppGroupChanges::default()) {
            for style in [Formal, Casual, VeryCasual, Excited] {
                let mut changes = AppGroupChanges::default();
                changes.set_style(&group.id, style).unwrap();
                assert_eq!(group_by_id(&group.id, &changes).style, style);
                assert_eq!(
                    group_for_app(None, "Unknown", &changes).style,
                    if group.id == OTHER_GROUP_ID {
                        style
                    } else {
                        Formal
                    }
                );
            }
        }
    }

    #[test]
    fn style_changes() {
        let mut changes = AppGroupChanges::default();
        changes
            .set_style(WORK_MESSAGES_ID, WritingStyle::Casual)
            .unwrap();
        assert_eq!(
            group_for_app(Some("slack"), "Slack", &changes).style,
            WritingStyle::Casual
        );
        assert_eq!(
            group_for_app(Some("com.apple.mail"), "Mail", &changes).style,
            WritingStyle::Formal
        );
        // Back to the default leaves no difference behind.
        changes
            .set_style(WORK_MESSAGES_ID, WritingStyle::Formal)
            .unwrap();
        assert_eq!(changes, AppGroupChanges::default());
        assert_eq!(
            changes.set_style("gone", WritingStyle::Casual),
            Err(GroupError::NotFound)
        );
        assert_eq!(group_by_id("gone", &changes).id, OTHER_GROUP_ID);
    }

    #[test]
    fn every_app_id_is_listed_once() {
        let mut seen = HashSet::new();
        for app in BUILT_IN_APPS {
            assert!(built_in_group(app.group).is_some());
            assert_ne!(app.group, OTHER_GROUP_ID);
            for id in app.ids {
                assert_eq!(*id, id.to_lowercase(), "{id} is lowercase");
                assert!(seen.insert(*id), "{id} is listed once");
            }
        }
    }
}
