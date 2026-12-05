//! App groups: which apps share a Style and Group type.
//!
//! The built-in groups and their apps live in code. Settings only hold the
//! user's differences from them ([`AppGroupChanges`]), so an update that
//! teaches Tiny Wispr a new app still puts it in its default group.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::languages::language_name;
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

/// An app from history that can be added to a group, with the group it is
/// in now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentApp {
    pub id: String,
    pub name: String,
    pub group_id: String,
}

/// `apps` with the group each one is in now.
pub fn with_groups(apps: Vec<AppRef>, changes: &AppGroupChanges) -> Vec<RecentApp> {
    apps.into_iter()
        .map(|app| with_group(app, changes))
        .collect()
}

/// `app` with the group it is in now.
pub fn with_group(app: AppRef, changes: &AppGroupChanges) -> RecentApp {
    RecentApp {
        group_id: group_for_app(Some(&app.id), &app.name, changes).id,
        id: app.id,
        name: app.name,
    }
}

/// The apps with App instructions, by the ids their files are kept under,
/// each with a name and the group it is in now. The name comes from the
/// built-in table, the user's placement or the apps dictated into, else
/// the id.
pub fn instructed_apps(
    ids: Vec<String>,
    recent: &[AppRef],
    changes: &AppGroupChanges,
) -> Vec<RecentApp> {
    let name_of = |id: &str| -> String {
        if let Some(known) = built_in_app(id) {
            return known.name.to_owned();
        }
        if let Some(placed) = changes.apps.get(id) {
            return placed.name.clone();
        }
        recent
            .iter()
            .find(|app| app_key(&app.id) == id || app_key(&app.name) == id)
            .map_or_else(|| id.to_owned(), |app| app.name.clone())
    };
    ids.into_iter()
        .map(|id| {
            let name = name_of(&id);
            RecentApp {
                group_id: group_for_app(Some(&id), &name, changes).id,
                id,
                name,
            }
        })
        .collect()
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
    /// Developer groups only: spell spoken file names from the Project.
    pub use_project_names: bool,
    /// The language Polish writes in, as an ISO code. `None`: the language
    /// the user speaks.
    pub write_in: Option<String>,
}

/// The user's changes to one built-in group.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_type: Option<GroupType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<WritingStyle>,
    /// Only `false` is stored; on is the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub use_project_names: Option<bool>,
    /// The user deleted the group: its default apps go to Other.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

/// A group the user created.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGroup {
    pub id: String,
    pub name: String,
    pub group_type: GroupType,
    pub style: WritingStyle,
    /// Only `false` is stored; on is the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_project_names: Option<bool>,
}

/// The longest group name, in characters.
pub const MAX_GROUP_NAME_CHARS: usize = 40;

/// Where the user put one app themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPlacement {
    pub name: String,
    /// The group id. Other means the user removed a built-in app from its
    /// default group.
    pub group: String,
}

/// The user's differences from the built-in groups: settings by group id,
/// and the apps they placed themselves by [`app_key`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppGroupChanges {
    pub groups: BTreeMap<String, GroupChange>,
    pub apps: BTreeMap<String, AppPlacement>,
    /// The groups the user created, in the order they were created.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom: Vec<CustomGroup>,
    /// The number in the last created group's id, so a deleted group's id
    /// is never given out again.
    #[serde(skip_serializing_if = "is_zero")]
    pub last_custom_id: u32,
    /// The "Write in" language by group id, for groups that chose one.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub write_in: BTreeMap<String, String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Argument of `update_app_group`: the fields to change, absent ones are
/// left alone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppGroupUpdate {
    pub name: Option<String>,
    pub group_type: Option<GroupType>,
    pub style: Option<WritingStyle>,
    pub use_project_names: Option<bool>,
    /// `null` sets the language the user speaks.
    #[serde(deserialize_with = "present")]
    pub write_in: Option<Option<String>>,
}

/// Tells a field set to `null` from one that is absent.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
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
    #[error("That app has no name or id")]
    NoApp,
    #[error("Tiny Wispr doesn't know that language")]
    UnknownLanguage,
    #[error("Other can't be renamed or deleted")]
    Reserved,
    #[error("Enter a name for the group")]
    EmptyName,
    #[error("Use 40 characters or fewer")]
    NameTooLong,
    #[error("There's already a group with that name")]
    NameTaken,
}

struct BuiltInGroup {
    id: &'static str,
    name: &'static str,
    group_type: GroupType,
    style: WritingStyle,
}

/// Other, the group every app that is in no other group is in.
const OTHER_GROUP: BuiltInGroup = BuiltInGroup {
    id: OTHER_GROUP_ID,
    name: "Other",
    group_type: GroupType::Writing,
    style: WritingStyle::Formal,
};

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
    OTHER_GROUP,
];

/// A known app: its display name and every id it goes by on each OS,
/// lowercased (macOS bundle ids, Windows exe names without `.exe`, X11
/// `WM_CLASS` names). The first id is the one shown as its [`AppRef`].
struct BuiltInApp {
    group: &'static str,
    name: &'static str,
    ids: &'static [&'static str],
    /// Pasting here must never run a command (terminal-safe paste).
    terminal: bool,
}

const fn app(group: &'static str, name: &'static str, ids: &'static [&'static str]) -> BuiltInApp {
    BuiltInApp {
        group,
        name,
        ids,
        terminal: false,
    }
}

const fn terminal(name: &'static str, ids: &'static [&'static str]) -> BuiltInApp {
    BuiltInApp {
        group: DEVELOPER_TOOLS_ID,
        name,
        ids,
        terminal: true,
    }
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
    app(D, "T3 Code", &["com.t3tools.t3code", "t3 code", "t3code"]),
    app(D, "Claude", &["com.anthropic.claudefordesktop", "claude"]),
    app(D, "ChatGPT", &["com.openai.chat", "chatgpt"]),
    app(D, "Codex", &["com.openai.codex", "codex"]),
    terminal("Terminal", &["com.apple.terminal"]),
    terminal("iTerm2", &["com.googlecode.iterm2"]),
    terminal("Warp", &["dev.warp.warp-stable", "warp", "dev.warp.warp"]),
    terminal("Ghostty", &["com.mitchellh.ghostty", "ghostty"]),
    terminal("kitty", &["net.kovidgoyal.kitty", "kitty"]),
    terminal("Alacritty", &["io.alacritty", "alacritty"]),
    terminal(
        "WezTerm",
        &[
            "com.github.wez.wezterm",
            "wezterm-gui",
            "org.wezfurlong.wezterm",
        ],
    ),
    terminal("Windows Terminal", &["windowsterminal"]),
    terminal("PowerShell", &["powershell", "pwsh"]),
    terminal("Command Prompt", &["cmd"]),
    terminal("GNOME Terminal", &["gnome-terminal-server"]),
    terminal("Konsole", &["konsole"]),
];

impl AppGroupChanges {
    /// Changes the fields of group `id` that `update` sets. Other can't be
    /// renamed. Nothing changes when any field is refused.
    pub fn update(&mut self, id: &str, update: AppGroupUpdate) -> Result<(), GroupError> {
        if !self.exists(id) {
            return Err(GroupError::NotFound);
        }
        let name = match update.name {
            Some(_) if id == OTHER_GROUP_ID => return Err(GroupError::Reserved),
            Some(name) => Some(self.check_name(&name, Some(id))?),
            None => None,
        };
        if let Some(Some(code)) = &update.write_in
            && language_name(code).is_none()
        {
            return Err(GroupError::UnknownLanguage);
        }
        match update.write_in {
            Some(Some(code)) => {
                self.write_in.insert(id.to_owned(), code);
            }
            Some(None) => {
                self.write_in.remove(id);
            }
            None => {}
        }
        let project_names = update.use_project_names.map(|on| (!on).then_some(false));
        if let Some(custom) = self.custom.iter_mut().find(|g| g.id == id) {
            if let Some(name) = name {
                custom.name = name;
            }
            if let Some(group_type) = update.group_type {
                custom.group_type = group_type;
            }
            if let Some(style) = update.style {
                custom.style = style;
            }
            if let Some(off) = project_names {
                custom.use_project_names = off;
            }
            return Ok(());
        }
        let built_in = built_in_group(id).ok_or(GroupError::NotFound)?;
        let change = self.groups.entry(id.to_owned()).or_default();
        if let Some(name) = name {
            change.name = (name != built_in.name).then_some(name);
        }
        if let Some(group_type) = update.group_type {
            change.group_type = (group_type != built_in.group_type).then_some(group_type);
        }
        if let Some(style) = update.style {
            change.style = (style != built_in.style).then_some(style);
        }
        if let Some(off) = project_names {
            change.use_project_names = off;
        }
        if *change == GroupChange::default() {
            self.groups.remove(id);
        }
        Ok(())
    }

    /// Creates a group with no apps and returns its id.
    pub fn create_group(
        &mut self,
        name: &str,
        group_type: GroupType,
        style: WritingStyle,
    ) -> Result<String, GroupError> {
        let name = self.check_name(name, None)?;
        self.last_custom_id += 1;
        let id = format!("group-{}", self.last_custom_id);
        self.custom.push(CustomGroup {
            id: id.clone(),
            name,
            group_type,
            style,
            use_project_names: None,
        });
        Ok(id)
    }

    /// Deletes group `id` and sends its apps to Other. A deleted built-in
    /// group comes back with "Restore built-in groups". Other can't be
    /// deleted.
    pub fn delete_group(&mut self, id: &str) -> Result<(), GroupError> {
        if id == OTHER_GROUP_ID {
            return Err(GroupError::Reserved);
        }
        if !self.exists(id) {
            return Err(GroupError::NotFound);
        }
        if built_in_group(id).is_some() {
            self.groups.insert(
                id.to_owned(),
                GroupChange {
                    deleted: true,
                    ..GroupChange::default()
                },
            );
        } else {
            self.custom.retain(|g| g.id != id);
        }
        self.write_in.remove(id);
        let defaults: BTreeMap<String, &str> = self
            .apps
            .keys()
            .filter_map(|key| Some((key.clone(), self.default_group(built_in_app(key)?))))
            .collect();
        self.apps.retain(|key, placed| {
            if placed.group != id {
                return true;
            }
            // A built-in app would go back to its default group: keep it
            // out of there.
            placed.group = OTHER_GROUP_ID.to_owned();
            defaults
                .get(key)
                .is_some_and(|default| *default != OTHER_GROUP_ID)
        });
        Ok(())
    }

    /// Puts `app` in group `id`, out of any group it was in. Other removes
    /// it from its group. Placing an app where it starts leaves no difference.
    pub fn place_app(&mut self, app: &AppRef, id: &str) -> Result<(), GroupError> {
        if !self.exists(id) {
            return Err(GroupError::NotFound);
        }
        let key = app_key(&app.id);
        if key.is_empty() {
            return Err(GroupError::NoApp);
        }
        let built_in = built_in_app(&key);
        match built_in {
            Some(known) => self.apps.retain(|k, _| !known.ids.contains(&k.as_str())),
            None => {
                self.apps.remove(&key);
            }
        }
        let default = built_in.map_or(OTHER_GROUP_ID, |known| self.default_group(known));
        if id != default {
            let name = match (app.name.trim(), built_in) {
                ("", Some(known)) => known.name.to_owned(),
                ("", None) => app.id.trim().to_owned(),
                (name, _) => name.to_owned(),
            };
            let key = built_in.map_or(key, |known| known.ids[0].to_owned());
            self.apps.insert(
                key,
                AppPlacement {
                    name,
                    group: id.to_owned(),
                },
            );
        }
        Ok(())
    }

    /// "Restore built-in groups": brings back deleted built-in groups, drops
    /// the changes to built-in groups and moves of built-in apps between
    /// built-in groups, and keeps the user's own groups and every app they
    /// placed in one of them. A created group named like a built-in one
    /// gets a number after its name.
    pub fn restore_defaults(&mut self) {
        self.groups.retain(|id, _| built_in_group(id).is_none());
        self.write_in.retain(|id, _| built_in_group(id).is_none());
        self.apps.retain(|key, placed| {
            built_in_app(key).is_none() || built_in_group(&placed.group).is_none()
        });
        for i in 0..self.custom.len() {
            let name = self.custom[i].name.clone();
            let taken = |changes: &Self, candidate: &str| {
                BUILT_IN_GROUPS.iter().any(|g| same_name(g.name, candidate))
                    || changes
                        .custom
                        .iter()
                        .enumerate()
                        .any(|(j, g)| j != i && same_name(&g.name, candidate))
            };
            if !BUILT_IN_GROUPS.iter().any(|g| same_name(g.name, &name)) {
                continue;
            }
            let renamed = (2..)
                .map(|n| format!("{name} {n}"))
                .find(|candidate| !taken(self, candidate));
            if let Some(renamed) = renamed {
                self.custom[i].name = renamed;
            }
        }
    }

    /// The user's placement of a built-in app under any of its ids.
    fn placement_of(&self, known: &BuiltInApp) -> Option<&AppPlacement> {
        known.ids.iter().find_map(|id| self.apps.get(*id))
    }

    /// Whether group `id` exists: Other, a built-in group the user didn't
    /// delete, or one they created.
    fn exists(&self, id: &str) -> bool {
        match built_in_group(id) {
            Some(_) if id == OTHER_GROUP_ID => true,
            Some(_) => !self.groups.get(id).is_some_and(|change| change.deleted),
            None => self.custom.iter().any(|g| g.id == id),
        }
    }

    /// Where a built-in app goes when the user hasn't placed it: its group
    /// from the table, or Other when the user deleted that group.
    fn default_group(&self, known: &BuiltInApp) -> &'static str {
        if self.exists(known.group) {
            known.group
        } else {
            OTHER_GROUP_ID
        }
    }

    /// The group a built-in app is in: the user's placement, then its
    /// default group.
    fn group_of_built_in(&self, known: &BuiltInApp) -> &str {
        self.placement_of(known)
            .map_or_else(|| self.default_group(known), |placed| placed.group.as_str())
    }

    /// `name` trimmed, when it is a valid name for group `except` (or a new
    /// group): not empty, not too long, and no other group has it.
    fn check_name(&self, name: &str, except: Option<&str>) -> Result<String, GroupError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(GroupError::EmptyName);
        }
        if name.chars().count() > MAX_GROUP_NAME_CHARS {
            return Err(GroupError::NameTooLong);
        }
        let taken = app_groups(self)
            .iter()
            .any(|g| Some(g.id.as_str()) != except && same_name(&g.name, name));
        if taken {
            return Err(GroupError::NameTaken);
        }
        Ok(name.to_owned())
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
            let Some(built_in) = built_in_group(id) else {
                continue;
            };
            if !self.groups.contains_key(id) && style != built_in.style {
                let change = GroupChange {
                    style: Some(style),
                    ..GroupChange::default()
                };
                self.groups.insert(id.to_owned(), change);
            }
        }
    }
}

fn built_in_group(id: &str) -> Option<&'static BuiltInGroup> {
    BUILT_IN_GROUPS.iter().find(|g| g.id == id)
}

/// How app ids are compared: trimmed, lowercased, without `.exe`.
pub fn app_key(id: &str) -> String {
    let key = id.trim().to_lowercase();
    match key.strip_suffix(".exe") {
        Some(stem) => stem.to_owned(),
        None => key,
    }
}

/// Every id an app goes by on any OS: a built-in app's ids from the table,
/// else `id` itself. Groups list a built-in app by its first id, which may
/// be another OS's.
pub fn all_ids(id: &str) -> Vec<String> {
    match built_in_app(&app_key(id)) {
        Some(known) => known.ids.iter().map(|&id| id.to_owned()).collect(),
        None => vec![id.to_owned()],
    }
}

fn built_in_app(key: &str) -> Option<&'static BuiltInApp> {
    BUILT_IN_APPS.iter().find(|app| app.ids.contains(&key))
}

/// A terminal the app knows, wherever the user put it: a pasted line break
/// there would run a command.
pub fn is_terminal(id: Option<&str>) -> bool {
    id.and_then(|id| built_in_app(&app_key(id)))
        .is_some_and(|app| app.terminal)
}

/// Whether a paste into this app must be terminal-safe: a terminal the app
/// knows, or any app in a Developer group.
pub fn needs_terminal_safe_paste(id: Option<&str>, name: &str, changes: &AppGroupChanges) -> bool {
    is_terminal(id) || group_for_app(id, name, changes).group_type == GroupType::Developer
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Group `id` with the user's changes, or `None` when there is no such
/// group.
fn resolve(id: &str, changes: &AppGroupChanges) -> Option<AppGroup> {
    if !changes.exists(id) {
        return None;
    }
    match built_in_group(id) {
        Some(built_in) => Some(resolve_built_in(built_in, changes)),
        None => {
            let custom = changes.custom.iter().find(|g| g.id == id)?;
            Some(with_apps(
                AppGroup {
                    id: id.to_owned(),
                    name: custom.name.clone(),
                    group_type: custom.group_type,
                    style: custom.style,
                    apps: Vec::new(),
                    built_in: false,
                    use_project_names: custom.use_project_names.unwrap_or(true),
                    write_in: changes.write_in.get(id).cloned(),
                },
                changes,
            ))
        }
    }
}

fn resolve_built_in(built_in: &BuiltInGroup, changes: &AppGroupChanges) -> AppGroup {
    let change = changes.groups.get(built_in.id).cloned().unwrap_or_default();
    let group = AppGroup {
        id: built_in.id.to_owned(),
        name: change.name.unwrap_or_else(|| built_in.name.to_owned()),
        group_type: change.group_type.unwrap_or(built_in.group_type),
        style: change.style.unwrap_or(built_in.style),
        apps: Vec::new(),
        built_in: true,
        use_project_names: change.use_project_names.unwrap_or(true),
        write_in: changes.write_in.get(built_in.id).cloned(),
    };
    with_apps(group, changes)
}

/// `group` with the apps in it. Other lists none.
fn with_apps(mut group: AppGroup, changes: &AppGroupChanges) -> AppGroup {
    if group.id == OTHER_GROUP_ID {
        return group;
    }
    let id = group.id.as_str();
    let built_in = BUILT_IN_APPS
        .iter()
        .filter(|app| changes.group_of_built_in(app) == id)
        .map(|app| AppRef {
            id: app.ids[0].to_owned(),
            name: app.name.to_owned(),
        });
    let mut placed: Vec<AppRef> = changes
        .apps
        .iter()
        .filter(|(key, placed)| placed.group == id && built_in_app(key).is_none())
        .map(|(key, placed)| AppRef {
            id: key.clone(),
            name: placed.name.clone(),
        })
        .collect();
    placed.sort_by_cached_key(|app| app.name.to_lowercase());
    group.apps = built_in.chain(placed).collect();
    group
}

/// Every group in display order: the built-in groups, the user's own
/// groups, then Other.
pub fn app_groups(changes: &AppGroupChanges) -> Vec<AppGroup> {
    let built_in = BUILT_IN_GROUPS
        .iter()
        .map(|g| g.id)
        .filter(|id| *id != OTHER_GROUP_ID);
    let custom = changes.custom.iter().map(|g| g.id.as_str());
    built_in
        .chain(custom)
        .chain([OTHER_GROUP_ID])
        .filter_map(|id| resolve(id, changes))
        .collect()
}

/// Group `id`, or Other when there is no such group.
pub fn group_by_id(id: &str, changes: &AppGroupChanges) -> AppGroup {
    resolve(id, changes).unwrap_or_else(|| resolve_built_in(&OTHER_GROUP, changes))
}

/// The id an app's App instructions are kept under, the one its group lists
/// it by. Found like [`group_for_app`]: the platform id, then the display
/// name. `None` when the app has neither.
pub fn app_id(id: Option<&str>, name: &str, changes: &AppGroupChanges) -> Option<String> {
    let known = |raw: &str| -> Option<String> {
        let key = app_key(raw);
        match built_in_app(&key) {
            Some(app) => Some(app.ids[0].to_owned()),
            None => (!key.is_empty() && changes.apps.contains_key(&key)).then_some(key),
        }
    };
    let id = id.map(app_key).filter(|key| !key.is_empty());
    let name_key = Some(app_key(name)).filter(|key| !key.is_empty());
    id.as_deref()
        .and_then(known)
        .or_else(|| known(name))
        .or(id)
        .or(name_key)
}

/// The group of an app: the user's own placement, then the built-in
/// default, then Other. The platform id is tried first, then the display
/// name.
pub fn group_for_app(id: Option<&str>, name: &str, changes: &AppGroupChanges) -> AppGroup {
    let lookup = |raw: &str| -> Option<&str> {
        let key = app_key(raw);
        if key.is_empty() {
            return None;
        }
        match built_in_app(&key) {
            Some(known) => Some(changes.group_of_built_in(known)),
            None => changes.apps.get(&key).map(|placed| placed.group.as_str()),
        }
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

    impl AppGroupChanges {
        fn update_style(&mut self, id: &str, style: WritingStyle) -> Result<(), GroupError> {
            let update = AppGroupUpdate {
                style: Some(style),
                ..AppGroupUpdate::default()
            };
            self.update(id, update)
        }
    }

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
            (Some("com.t3tools.t3code"), "T3 Code", DEVELOPER_TOOLS_ID),
            (Some("T3 Code.exe"), "T3 Code", DEVELOPER_TOOLS_ID),
            (
                Some("com.anthropic.claudefordesktop"),
                "Claude",
                DEVELOPER_TOOLS_ID,
            ),
            (Some("claude.exe"), "Claude", DEVELOPER_TOOLS_ID),
            (Some("com.openai.chat"), "ChatGPT", DEVELOPER_TOOLS_ID),
            (Some("ChatGPT.exe"), "ChatGPT", DEVELOPER_TOOLS_ID),
            (Some("com.openai.codex"), "Codex", DEVELOPER_TOOLS_ID),
            (Some("Codex.exe"), "Codex", DEVELOPER_TOOLS_ID),
            (Some("dev.warp.Warp-Stable"), "Warp", DEVELOPER_TOOLS_ID),
            (Some("com.googlecode.iterm2"), "iTerm2", DEVELOPER_TOOLS_ID),
            (Some("com.apple.Terminal"), "Terminal", DEVELOPER_TOOLS_ID),
            (Some("Cursor.exe"), "Cursor", DEVELOPER_TOOLS_ID),
            (Some("Code.exe"), "Code", DEVELOPER_TOOLS_ID),
            (Some("pwsh.exe"), "PowerShell", DEVELOPER_TOOLS_ID),
            (
                Some("org.wezfurlong.wezterm"),
                "WezTerm",
                DEVELOPER_TOOLS_ID,
            ),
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
                changes.update_style(&group.id, style).unwrap();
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
            .update_style(WORK_MESSAGES_ID, WritingStyle::Casual)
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
            .update_style(WORK_MESSAGES_ID, WritingStyle::Formal)
            .unwrap();
        assert_eq!(changes, AppGroupChanges::default());
        assert_eq!(
            changes.update_style("gone", WritingStyle::Casual),
            Err(GroupError::NotFound)
        );
        assert_eq!(group_by_id("gone", &changes).id, OTHER_GROUP_ID);
    }

    #[test]
    fn project_file_names_are_on_until_turned_off() {
        let code = |changes: &AppGroupChanges| {
            group_for_app(Some("com.microsoft.vscode"), "Code", changes).use_project_names
        };
        let mut changes = AppGroupChanges::default();
        assert!(code(&changes));
        let off = AppGroupUpdate {
            use_project_names: Some(false),
            ..AppGroupUpdate::default()
        };
        changes.update(DEVELOPER_TOOLS_ID, off).unwrap();
        assert!(!code(&changes));
        let json = serde_json::to_value(&changes).unwrap();
        assert_eq!(
            json["groups"][DEVELOPER_TOOLS_ID],
            serde_json::json!({ "useProjectNames": false })
        );
        let on = AppGroupUpdate {
            use_project_names: Some(true),
            ..AppGroupUpdate::default()
        };
        changes.update(DEVELOPER_TOOLS_ID, on).unwrap();
        assert_eq!(changes, AppGroupChanges::default());
    }

    fn app_ref(id: &str, name: &str) -> AppRef {
        AppRef {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    fn names(group: &AppGroup) -> Vec<&str> {
        group.apps.iter().map(|a| a.name.as_str()).collect()
    }

    fn group_of(id: &str, name: &str, changes: &AppGroupChanges) -> String {
        group_for_app(Some(id), name, changes).id
    }

    #[test]
    fn resolution_with_user_placements() {
        let mut changes = AppGroupChanges::default();
        let slack = app_ref("com.tinyspeck.slackmacgap", "Slack");
        let notes = app_ref("com.apple.Notes", "Notes");
        let mail = app_ref("com.apple.mail", "Mail");
        changes.place_app(&slack, PERSONAL_MESSAGES_ID).unwrap();
        changes.place_app(&notes, WORK_MESSAGES_ID).unwrap();
        changes.place_app(&mail, OTHER_GROUP_ID).unwrap();

        // (platform id, name, expected group)
        let cases: &[(&str, &str, &str)] = &[
            // Moved: the placement follows the app to every id it goes by.
            ("com.tinyspeck.slackmacgap", "Slack", PERSONAL_MESSAGES_ID),
            ("slack.exe", "Slack", PERSONAL_MESSAGES_ID),
            // Added: an app the built-in table doesn't know, any case.
            ("COM.APPLE.NOTES", "Notes", WORK_MESSAGES_ID),
            // Removed: falls back to Other.
            ("com.apple.mail", "Mail", OTHER_GROUP_ID),
            // Untouched: the built-in default, then Other.
            ("com.microsoft.teams2", "Microsoft Teams", WORK_MESSAGES_ID),
            ("org.mozilla.firefox", "Firefox", OTHER_GROUP_ID),
        ];
        for (id, name, expected) in cases {
            assert_eq!(group_of(id, name, &changes), *expected, "{id}");
        }

        let groups = app_groups(&changes);
        let by_id = |id: &str| groups.iter().find(|g| g.id == id).unwrap();
        assert!(names(by_id(PERSONAL_MESSAGES_ID)).contains(&"Slack"));
        assert!(!names(by_id(WORK_MESSAGES_ID)).contains(&"Slack"));
        assert!(names(by_id(WORK_MESSAGES_ID)).contains(&"Notes"));
        assert!(!names(by_id(EMAIL_ID)).contains(&"Mail"));
        assert!(by_id(OTHER_GROUP_ID).apps.is_empty());
        let listed: Vec<&str> = groups.iter().flat_map(names).collect();
        let mut unique = listed.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(listed.len(), unique.len(), "an app is in one group");
    }

    #[test]
    fn recent_apps_say_which_group_they_are_in() {
        let mut changes = AppGroupChanges::default();
        changes
            .place_app(&app_ref("slack", "Slack"), EMAIL_ID)
            .unwrap();
        let apps = vec![
            app_ref("slack.exe", "Slack"),
            app_ref("com.apple.Notes", "Notes"),
        ];
        let groups: Vec<(String, String)> = with_groups(apps, &changes)
            .into_iter()
            .map(|app| (app.id, app.group_id))
            .collect();
        assert_eq!(
            groups,
            [
                ("slack.exe".to_owned(), EMAIL_ID.to_owned()),
                ("com.apple.Notes".to_owned(), OTHER_GROUP_ID.to_owned()),
            ]
        );
    }

    #[test]
    fn placing_an_app_where_it_starts_leaves_no_difference() {
        let mut changes = AppGroupChanges::default();
        let slack = app_ref("slack", "Slack");
        let notes = app_ref("com.apple.notes", "Notes");
        changes.place_app(&slack, EMAIL_ID).unwrap();
        changes.place_app(&notes, EMAIL_ID).unwrap();
        changes.place_app(&slack, WORK_MESSAGES_ID).unwrap();
        changes.place_app(&notes, OTHER_GROUP_ID).unwrap();
        assert_eq!(changes, AppGroupChanges::default());
        assert_eq!(changes.place_app(&notes, "gone"), Err(GroupError::NotFound));
        assert_eq!(
            changes.place_app(&app_ref(" ", ""), EMAIL_ID),
            Err(GroupError::NoApp)
        );
    }

    #[test]
    fn an_app_without_an_id_is_placed_by_name() {
        let mut changes = AppGroupChanges::default();
        changes
            .place_app(&app_ref("Notes", "Notes"), EMAIL_ID)
            .unwrap();
        assert_eq!(group_for_app(None, "Notes", &changes).id, EMAIL_ID);
    }

    #[test]
    fn apps_new_to_the_built_in_table_keep_the_users_placement() {
        // Settings saved by an older version, before Slack was built in and
        // before Zulip was: Slack was placed by the user, Zulip never was.
        let saved: AppGroupChanges = serde_json::from_str(
            r#"{"groups":{},"apps":{"slack":{"name":"Slack","group":"email"}}}"#,
        )
        .unwrap();
        assert_eq!(
            group_of("com.tinyspeck.slackmacgap", "Slack", &saved),
            EMAIL_ID
        );
        assert_eq!(
            group_of("com.electron.zulip", "Zulip", &saved),
            WORK_MESSAGES_ID
        );
        let groups = app_groups(&saved);
        assert!(names(&groups[2]).contains(&"Slack"));
        assert!(!names(&groups[1]).contains(&"Slack"));
    }

    #[test]
    fn restore_drops_built_in_changes_and_keeps_the_users_own_apps() {
        let mut changes = AppGroupChanges::default();
        changes
            .update_style(WORK_MESSAGES_ID, WritingStyle::Casual)
            .unwrap();
        changes
            .update_style(OTHER_GROUP_ID, WritingStyle::Excited)
            .unwrap();
        changes
            .place_app(&app_ref("slack", "Slack"), PERSONAL_MESSAGES_ID)
            .unwrap();
        changes
            .place_app(&app_ref("com.apple.mail", "Mail"), OTHER_GROUP_ID)
            .unwrap();
        changes
            .place_app(&app_ref("com.apple.notes", "Notes"), EMAIL_ID)
            .unwrap();

        changes.restore_defaults();

        let mut expected = AppGroupChanges::default();
        expected
            .place_app(&app_ref("com.apple.notes", "Notes"), EMAIL_ID)
            .unwrap();
        assert_eq!(changes, expected);
        assert_eq!(group_of("slack", "Slack", &changes), WORK_MESSAGES_ID);
        assert_eq!(group_of("com.apple.mail", "Mail", &changes), EMAIL_ID);
        assert_eq!(group_of("com.apple.notes", "Notes", &changes), EMAIL_ID);
    }

    #[test]
    fn placements_round_trip_through_settings_json() {
        let mut changes = AppGroupChanges::default();
        changes
            .place_app(&app_ref("Notes.exe", "Notes"), EMAIL_ID)
            .unwrap();
        let json = serde_json::to_string(&changes).unwrap();
        assert_eq!(
            json,
            r#"{"groups":{},"apps":{"notes":{"name":"Notes","group":"email"}}}"#
        );
        assert_eq!(
            serde_json::from_str::<AppGroupChanges>(&json).unwrap(),
            changes
        );
        // Settings from before placements existed still load.
        assert_eq!(
            serde_json::from_str::<AppGroupChanges>(r#"{"groups":{}}"#).unwrap(),
            AppGroupChanges::default()
        );
    }

    #[test]
    fn terminals_are_known_by_id_on_every_os() {
        let terminals = [
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "dev.warp.Warp-Stable",
            "com.mitchellh.ghostty",
            "WindowsTerminal.exe",
            "pwsh.exe",
            "cmd.exe",
            "gnome-terminal-server",
            "kitty",
        ];
        for id in terminals {
            assert!(is_terminal(Some(id)), "{id}");
        }
        let not_terminals = [
            Some("com.microsoft.VSCode"),
            Some("com.t3tools.t3code"),
            Some("com.anthropic.claudefordesktop"),
            Some("com.apple.Notes"),
            Some("com.example.unknown"),
            None,
        ];
        for id in not_terminals {
            assert!(!is_terminal(id), "{id:?}");
        }
    }

    #[test]
    fn a_built_in_app_answers_to_all_its_ids() {
        assert_eq!(
            all_ids("com.tinyspeck.slackmacgap"),
            ["com.tinyspeck.slackmacgap", "slack"]
        );
        assert_eq!(all_ids("Slack.exe")[0], "com.tinyspeck.slackmacgap");
        assert_eq!(all_ids("com.example.unknown"), ["com.example.unknown"]);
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

    #[test]
    fn an_app_has_one_id_wherever_it_is_and_however_it_reports_itself() {
        let none = AppGroupChanges::default();
        let cases: &[(Option<&str>, &str, Option<&str>)] = &[
            (Some("com.apple.mail"), "Mail", Some("com.apple.mail")),
            (Some(" com.apple.Mail "), "Mail", Some("com.apple.mail")),
            (Some("code"), "Code", Some("com.microsoft.vscode")),
            (Some("Notes.exe"), "Notes", Some("notes")),
            (None, "Visual Studio Code", Some("visual studio code")),
            (Some(""), "Notes", Some("notes")),
            (None, " ", None),
        ];
        for (id, name, expected) in cases {
            assert_eq!(
                app_id(*id, name, &none).as_deref(),
                *expected,
                "{id:?} {name:?}"
            );
        }

        // An app placed by its name keeps that id after it reports one.
        let mut changes = AppGroupChanges::default();
        changes
            .place_app(&app_ref("Scrivener", "Scrivener"), EMAIL_ID)
            .unwrap();
        assert_eq!(
            app_id(Some("com.lit.scrivener"), "Scrivener", &changes).as_deref(),
            Some("scrivener")
        );

        // The id is the one its group lists, in any group.
        changes
            .place_app(&app_ref("code", "Code"), WORK_MESSAGES_ID)
            .unwrap();
        let listed = group_by_id(WORK_MESSAGES_ID, &changes)
            .apps
            .into_iter()
            .find(|app| app.name == "Visual Studio Code")
            .map(|app| app.id);
        assert_eq!(listed.as_deref(), Some("com.microsoft.vscode"));
    }
}

#[cfg(test)]
mod custom_group_tests {
    use super::*;

    #[test]
    fn instructed_apps_have_a_name_and_their_group() {
        let mut changes = AppGroupChanges::default();
        changes.delete_group(EMAIL_ID).unwrap();
        changes
            .place_app(&app_ref("com.figma.desktop", "Figma"), WORK_MESSAGES_ID)
            .unwrap();
        let ids = vec![
            "com.apple.mail".to_owned(),
            "com.figma.desktop".to_owned(),
            "com.example.notebook".to_owned(),
            "org.example.gone".to_owned(),
        ];
        let recent = [app_ref("com.example.Notebook", "Notebook")];
        let apps = instructed_apps(ids, &recent, &changes);
        let got: Vec<_> = apps
            .iter()
            .map(|a| (a.id.as_str(), a.name.as_str(), a.group_id.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("com.apple.mail", "Mail", OTHER_GROUP_ID),
                ("com.figma.desktop", "Figma", WORK_MESSAGES_ID),
                ("com.example.notebook", "Notebook", OTHER_GROUP_ID),
                ("org.example.gone", "org.example.gone", OTHER_GROUP_ID),
            ]
        );
    }

    fn app_ref(id: &str, name: &str) -> AppRef {
        AppRef {
            id: id.into(),
            name: name.into(),
        }
    }

    fn ids(changes: &AppGroupChanges) -> Vec<String> {
        app_groups(changes).into_iter().map(|g| g.id).collect()
    }

    fn group_of(id: &str, name: &str, changes: &AppGroupChanges) -> String {
        group_for_app(Some(id), name, changes).id
    }

    #[test]
    fn a_created_group_comes_before_other_and_takes_apps() {
        let mut changes = AppGroupChanges::default();
        let id = changes
            .create_group("  Notes apps ", GroupType::Writing, WritingStyle::Casual)
            .unwrap();
        let groups = app_groups(&changes);
        assert_eq!(groups.len(), 6);
        let created = &groups[4];
        assert_eq!(created.id, id);
        assert_eq!(created.name, "Notes apps");
        assert_eq!(created.group_type, GroupType::Writing);
        assert_eq!(created.style, WritingStyle::Casual);
        assert!(!created.built_in);
        assert!(created.apps.is_empty());
        assert_eq!(groups[5].id, OTHER_GROUP_ID);

        changes
            .place_app(&app_ref("com.apple.notes", "Notes"), &id)
            .unwrap();
        changes.place_app(&app_ref("slack", "Slack"), &id).unwrap();
        assert_eq!(group_of("com.apple.notes", "Notes", &changes), id);
        assert_eq!(group_of("com.tinyspeck.slackmacgap", "Slack", &changes), id);
        let names: Vec<_> = group_by_id(&id, &changes)
            .apps
            .into_iter()
            .map(|a| a.name)
            .collect();
        assert_eq!(names, ["Slack", "Notes"]);

        let json = serde_json::to_string(&changes).unwrap();
        assert_eq!(
            serde_json::from_str::<AppGroupChanges>(&json).unwrap(),
            changes
        );
    }

    #[test]
    fn created_groups_get_new_ids() {
        let mut changes = AppGroupChanges::default();
        let a = changes
            .create_group("A", GroupType::Writing, WritingStyle::Formal)
            .unwrap();
        let b = changes
            .create_group("B", GroupType::Developer, WritingStyle::Formal)
            .unwrap();
        assert_ne!(a, b);
        changes.delete_group(&b).unwrap();
        let c = changes
            .create_group("C", GroupType::Email, WritingStyle::Formal)
            .unwrap();
        assert_ne!(c, b, "a deleted group's id is not given out again");
        assert_eq!(ids(&changes)[4..], [a, c, OTHER_GROUP_ID.to_owned()]);
    }

    fn rename(name: &str) -> AppGroupUpdate {
        AppGroupUpdate {
            name: Some(name.into()),
            ..AppGroupUpdate::default()
        }
    }

    #[test]
    fn group_names_are_checked() {
        let mut changes = AppGroupChanges::default();
        let custom = changes
            .create_group("Notes apps", GroupType::Writing, WritingStyle::Formal)
            .unwrap();
        let long = "x".repeat(MAX_GROUP_NAME_CHARS + 1);
        let fits = "é".repeat(MAX_GROUP_NAME_CHARS);
        let cases: &[(&str, &str, Result<(), GroupError>)] = &[
            (EMAIL_ID, "", Err(GroupError::EmptyName)),
            (EMAIL_ID, "   ", Err(GroupError::EmptyName)),
            (EMAIL_ID, &long, Err(GroupError::NameTooLong)),
            (EMAIL_ID, &fits, Ok(())),
            (EMAIL_ID, "work messages", Err(GroupError::NameTaken)),
            (EMAIL_ID, " NOTES APPS ", Err(GroupError::NameTaken)),
            (EMAIL_ID, "other", Err(GroupError::NameTaken)),
            (EMAIL_ID, "Email", Ok(())),
            (&custom, "notes Apps", Ok(())),
            (&custom, "Email", Err(GroupError::NameTaken)),
            (OTHER_GROUP_ID, "Everything else", Err(GroupError::Reserved)),
            ("nope", "Nope", Err(GroupError::NotFound)),
        ];
        for (id, name, expected) in cases {
            let mut attempt = changes.clone();
            let result = attempt.update(id, rename(name));
            assert_eq!(&result, expected, "{id} -> {name:?}");
            if result.is_err() {
                assert_eq!(attempt, changes, "a refused change changes nothing");
            }
        }
        for (name, expected) in [
            ("", GroupError::EmptyName),
            (&long, GroupError::NameTooLong),
            ("Developer Tools", GroupError::NameTaken),
        ] {
            assert_eq!(
                changes.create_group(name, GroupType::Writing, WritingStyle::Formal),
                Err(expected)
            );
        }
    }

    #[test]
    fn renaming_and_retyping_are_stored_as_differences() {
        let mut changes = AppGroupChanges::default();
        changes.update(EMAIL_ID, rename(" Mail ")).unwrap();
        let retype = AppGroupUpdate {
            group_type: Some(GroupType::Messages),
            ..AppGroupUpdate::default()
        };
        changes.update(OTHER_GROUP_ID, retype.clone()).unwrap();
        assert_eq!(group_by_id(EMAIL_ID, &changes).name, "Mail");
        let other = group_by_id(OTHER_GROUP_ID, &changes);
        assert_eq!(
            (other.name.as_str(), other.group_type),
            ("Other", GroupType::Messages)
        );
        assert_eq!(
            serde_json::to_string(&changes).unwrap(),
            r#"{"groups":{"email":{"name":"Mail"},"other":{"groupType":"messages"}},"apps":{}}"#
        );
        // Back to the defaults leaves no difference.
        changes.update(EMAIL_ID, rename("Email")).unwrap();
        let writing = AppGroupUpdate {
            group_type: Some(GroupType::Writing),
            ..AppGroupUpdate::default()
        };
        changes.update(OTHER_GROUP_ID, writing).unwrap();
        assert_eq!(changes, AppGroupChanges::default());
    }

    #[test]
    fn other_cant_be_renamed_or_deleted() {
        let mut changes = AppGroupChanges::default();
        assert_eq!(
            changes.delete_group(OTHER_GROUP_ID),
            Err(GroupError::Reserved)
        );
        assert_eq!(
            changes.update(OTHER_GROUP_ID, rename("Rest")),
            Err(GroupError::Reserved)
        );
        // A hand-edited settings file can't delete it either.
        let edited: AppGroupChanges =
            serde_json::from_str(r#"{"groups":{"other":{"deleted":true}}}"#).unwrap();
        assert_eq!(
            ids(&edited).last().map(String::as_str),
            Some(OTHER_GROUP_ID)
        );
    }

    #[test]
    fn deleting_a_group_sends_its_apps_to_other() {
        let notes = app_ref("com.apple.notes", "Notes");
        let slack = app_ref("com.tinyspeck.slackmacgap", "Slack");
        let mail = app_ref("com.apple.mail", "Mail");
        // (group to delete, app, where it was placed (None = its default), group after)
        let cases: &[(&str, &AppRef, Option<&str>, &str)] = &[
            // A built-in group's default apps stop resolving to it.
            (EMAIL_ID, &mail, None, OTHER_GROUP_ID),
            // An app the user moved into the deleted group goes to Other,
            // not back to its default group.
            (EMAIL_ID, &slack, Some(EMAIL_ID), OTHER_GROUP_ID),
            (EMAIL_ID, &notes, Some(EMAIL_ID), OTHER_GROUP_ID),
            // Apps elsewhere stay where they are.
            (EMAIL_ID, &slack, None, WORK_MESSAGES_ID),
            (EMAIL_ID, &mail, Some(WORK_MESSAGES_ID), WORK_MESSAGES_ID),
            (
                EMAIL_ID,
                &notes,
                Some(DEVELOPER_TOOLS_ID),
                DEVELOPER_TOOLS_ID,
            ),
            ("custom", &slack, Some("custom"), OTHER_GROUP_ID),
            ("custom", &notes, Some("custom"), OTHER_GROUP_ID),
            ("custom", &mail, None, EMAIL_ID),
        ];
        for (deleted, app, placed, expected) in cases {
            let mut changes = AppGroupChanges::default();
            let custom = changes
                .create_group("Mine", GroupType::Writing, WritingStyle::Formal)
                .unwrap();
            let real = |id: &str| {
                if id == "custom" {
                    custom.clone()
                } else {
                    id.to_owned()
                }
            };
            if let Some(placed) = placed {
                changes.place_app(app, &real(placed)).unwrap();
            }
            changes.delete_group(&real(deleted)).unwrap();
            let after = group_of(&app.id, &app.name, &changes);
            assert_eq!(
                after,
                real(expected),
                "delete {deleted}, {} in {placed:?}",
                app.name
            );
            assert!(!ids(&changes).contains(&real(deleted)));
            assert_eq!(
                changes.delete_group(&real(deleted)),
                Err(GroupError::NotFound)
            );
            assert_eq!(
                changes.place_app(app, &real(deleted)),
                Err(GroupError::NotFound)
            );
        }
    }

    #[test]
    fn restore_brings_back_deleted_groups_and_keeps_the_users_own() {
        let mut changes = AppGroupChanges::default();
        changes.update(WORK_MESSAGES_ID, rename("Team")).unwrap();
        changes.delete_group(EMAIL_ID).unwrap();
        let mine = changes
            .create_group("Email", GroupType::Email, WritingStyle::Casual)
            .unwrap();
        changes
            .place_app(&app_ref("com.apple.notes", "Notes"), &mine)
            .unwrap();
        changes
            .place_app(&app_ref("com.apple.mail", "Mail"), &mine)
            .unwrap();

        changes.restore_defaults();

        let groups = app_groups(&changes);
        let names: Vec<_> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Personal messages",
                "Work messages",
                "Email",
                "Developer tools",
                "Email 2",
                "Other"
            ]
        );
        assert_eq!(group_of("com.apple.mail", "Mail", &changes), mine);
        assert_eq!(group_of("com.apple.notes", "Notes", &changes), mine);
        assert_eq!(groups[4].style, WritingStyle::Casual);
    }

    /// An update that adds an app to a built-in group's table: settings
    /// saved before it never mention the app.
    #[test]
    fn an_app_new_in_an_update_arrives_in_its_default_group() {
        let saved = r#"{
            "groups": {
                "work-messages": {"name": "Team", "style": "casual"},
                "email": {"deleted": true}
            },
            "apps": {
                "com.microsoft.teams2": {"name": "Microsoft Teams", "group": "personal-messages"},
                "com.apple.notes": {"name": "Notes", "group": "work-messages"}
            },
            "custom": [{"id": "group-1", "name": "Mine", "groupType": "writing", "style": "formal"}],
            "lastCustomId": 1
        }"#;
        let changes: AppGroupChanges = serde_json::from_str(saved).unwrap();
        // Slack and Thunderbird stand for apps the saved settings have never seen.
        assert_eq!(group_of("slack", "Slack", &changes), WORK_MESSAGES_ID);
        assert!(names_in(WORK_MESSAGES_ID, &changes).contains(&"Slack".to_owned()));
        // Unless the user deleted that group...
        assert_eq!(
            group_of("thunderbird", "Thunderbird", &changes),
            OTHER_GROUP_ID
        );
        // ...or placed the app themselves.
        assert_eq!(
            group_of("com.microsoft.teams2", "Microsoft Teams", &changes),
            PERSONAL_MESSAGES_ID
        );
    }

    fn names_in(id: &str, changes: &AppGroupChanges) -> Vec<String> {
        group_by_id(id, changes)
            .apps
            .into_iter()
            .map(|a| a.name)
            .collect()
    }
}

#[cfg(test)]
mod write_in_tests {
    use super::*;

    fn write_in(lang: Option<&str>) -> AppGroupUpdate {
        AppGroupUpdate {
            write_in: Some(lang.map(str::to_owned)),
            ..AppGroupUpdate::default()
        }
    }

    #[test]
    fn write_in_is_the_spoken_language_until_a_group_chooses_one() {
        let mut changes = AppGroupChanges::default();
        assert!(app_groups(&changes).iter().all(|g| g.write_in.is_none()));
        changes
            .update(WORK_MESSAGES_ID, write_in(Some("en")))
            .unwrap();
        changes
            .update(OTHER_GROUP_ID, write_in(Some("de")))
            .unwrap();
        let slack = group_for_app(Some("com.tinyspeck.slackmacgap"), "Slack", &changes);
        assert_eq!(slack.write_in.as_deref(), Some("en"));
        assert_eq!(
            group_for_app(None, "Unknown", &changes).write_in.as_deref(),
            Some("de")
        );
        assert_eq!(group_by_id(EMAIL_ID, &changes).write_in, None);
        let json = serde_json::to_value(&changes).unwrap();
        assert_eq!(
            json["writeIn"],
            serde_json::json!({ "other": "de", "work-messages": "en" })
        );

        changes.update(WORK_MESSAGES_ID, write_in(None)).unwrap();
        changes.update(OTHER_GROUP_ID, write_in(None)).unwrap();
        assert_eq!(changes, AppGroupChanges::default());
        assert!(
            serde_json::to_value(&changes)
                .unwrap()
                .get("writeIn")
                .is_none()
        );
    }

    #[test]
    fn an_update_without_write_in_leaves_it_alone() {
        let mut changes = AppGroupChanges::default();
        changes.update(EMAIL_ID, write_in(Some("es"))).unwrap();
        let style = AppGroupUpdate {
            style: Some(WritingStyle::Casual),
            ..AppGroupUpdate::default()
        };
        changes.update(EMAIL_ID, style).unwrap();
        assert_eq!(
            group_by_id(EMAIL_ID, &changes).write_in.as_deref(),
            Some("es")
        );
        let cleared: AppGroupUpdate = serde_json::from_str(r#"{"writeIn":null}"#).unwrap();
        assert_eq!(cleared.write_in, Some(None));
        let absent: AppGroupUpdate = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.write_in, None);
    }

    #[test]
    fn write_in_takes_only_known_languages_and_known_groups() {
        let mut changes = AppGroupChanges::default();
        assert_eq!(
            changes.update(EMAIL_ID, write_in(Some("xx"))),
            Err(GroupError::UnknownLanguage)
        );
        assert_eq!(
            changes.update("gone", write_in(Some("en"))),
            Err(GroupError::NotFound)
        );
        assert_eq!(changes, AppGroupChanges::default());
    }

    #[test]
    fn a_custom_group_takes_write_in_and_deleting_a_group_drops_it() {
        let mut changes = AppGroupChanges::default();
        let id = changes
            .create_group("Clients", GroupType::Email, WritingStyle::Formal)
            .unwrap();
        changes.update(&id, write_in(Some("fr"))).unwrap();
        changes.update(EMAIL_ID, write_in(Some("de"))).unwrap();
        assert_eq!(group_by_id(&id, &changes).write_in.as_deref(), Some("fr"));
        changes.restore_defaults();
        assert_eq!(group_by_id(&id, &changes).write_in.as_deref(), Some("fr"));
        changes.update(EMAIL_ID, write_in(Some("de"))).unwrap();
        changes.delete_group(&id).unwrap();
        changes.delete_group(EMAIL_ID).unwrap();
        assert!(changes.write_in.is_empty());
    }

    #[test]
    fn restoring_default_groups_resets_their_write_in() {
        let mut changes = AppGroupChanges::default();
        changes
            .update(WORK_MESSAGES_ID, write_in(Some("en")))
            .unwrap();
        changes.restore_defaults();
        assert_eq!(group_by_id(WORK_MESSAGES_ID, &changes).write_in, None);
    }
}
