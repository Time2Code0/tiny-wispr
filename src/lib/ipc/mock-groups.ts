import type {
  AppGroup,
  AppGroupChanges,
  AppGroupUpdate,
  GroupType,
  WritingStyle,
} from "./types";

import { IpcError } from "./errors";

/** Mirrors `tw_core::groups`: the built-in groups and apps, and the rules for
 * applying the user's changes to them. */
export const OTHER_GROUP_ID = "other";

const BUILT_IN_GROUPS: readonly {
  groupType: GroupType;
  id: string;
  name: string;
  style: WritingStyle;
}[] = [
  {
    groupType: "messages",
    id: "personal-messages",
    name: "Personal messages",
    style: "formal",
  },
  {
    groupType: "messages",
    id: "work-messages",
    name: "Work messages",
    style: "formal",
  },
  { groupType: "email", id: "email", name: "Email", style: "formal" },
  {
    groupType: "developer",
    id: "developer-tools",
    name: "Developer tools",
    style: "formal",
  },
  { groupType: "writing", id: OTHER_GROUP_ID, name: "Other", style: "formal" },
];

/** Every id an app goes by on each OS, lowercased. The first is its `AppRef` id. */
const BUILT_IN_APPS: readonly {
  group: string;
  ids: readonly string[];
  name: string;
}[] = [
  {
    group: "personal-messages",
    ids: ["com.apple.mobilesms", "com.apple.ichat"],
    name: "Messages",
  },
  {
    group: "personal-messages",
    ids: [
      "net.whatsapp.whatsapp",
      "desktop.whatsapp",
      "whatsapp",
      "whatsapp.root",
    ],
    name: "WhatsApp",
  },
  {
    group: "personal-messages",
    ids: [
      "ru.keepcoder.telegram",
      "org.telegram.desktop",
      "com.tdesktop.telegram",
      "telegram",
      "telegram-desktop",
      "telegramdesktop",
    ],
    name: "Telegram",
  },
  {
    group: "personal-messages",
    ids: ["org.whispersystems.signal-desktop", "signal", "signal desktop"],
    name: "Signal",
  },
  {
    group: "personal-messages",
    ids: ["com.hnc.discord", "discord"],
    name: "Discord",
  },
  {
    group: "personal-messages",
    ids: ["com.facebook.archon", "messenger"],
    name: "Messenger",
  },
  {
    group: "personal-messages",
    ids: ["jp.naver.line.mac", "line"],
    name: "LINE",
  },
  {
    group: "personal-messages",
    ids: ["com.viber.osx", "viber"],
    name: "Viber",
  },
  {
    group: "personal-messages",
    ids: ["im.riot.app", "element"],
    name: "Element",
  },
  {
    group: "personal-messages",
    ids: ["com.skype.skype", "skype"],
    name: "Skype",
  },
  {
    group: "work-messages",
    ids: ["com.tinyspeck.slackmacgap", "slack"],
    name: "Slack",
  },
  {
    group: "work-messages",
    ids: [
      "com.microsoft.teams2",
      "com.microsoft.teams",
      "ms-teams",
      "teams",
      "microsoft teams",
    ],
    name: "Microsoft Teams",
  },
  {
    group: "work-messages",
    ids: ["com.mattermost.desktop", "mattermost"],
    name: "Mattermost",
  },
  {
    group: "work-messages",
    ids: ["com.electron.zulip", "zulip"],
    name: "Zulip",
  },
  {
    group: "work-messages",
    ids: ["chat.rocket", "rocket.chat"],
    name: "Rocket.Chat",
  },
  { group: "work-messages", ids: ["us.zoom.xos", "zoom"], name: "Zoom" },
  { group: "work-messages", ids: ["com.google.chat"], name: "Google Chat" },
  {
    group: "work-messages",
    ids: ["com.webex.meetingmanager", "cisco webex meetings"],
    name: "Webex",
  },
  { group: "email", ids: ["com.apple.mail"], name: "Mail" },
  {
    group: "email",
    ids: ["com.microsoft.outlook", "outlook", "olk"],
    name: "Outlook",
  },
  {
    group: "email",
    ids: ["com.readdle.smartemail-mac", "com.readdle.spark", "spark"],
    name: "Spark",
  },
  {
    group: "email",
    ids: ["com.superhuman.electron", "superhuman"],
    name: "Superhuman",
  },
  { group: "email", ids: ["com.mimestream.mimestream"], name: "Mimestream" },
  {
    group: "email",
    ids: ["org.mozilla.thunderbird", "thunderbird"],
    name: "Thunderbird",
  },
  {
    group: "email",
    ids: ["com.airmailapp.airmail5", "it.bloop.airmail2"],
    name: "Airmail",
  },
  { group: "email", ids: ["com.freron.mailmate"], name: "MailMate" },
  { group: "email", ids: ["com.canarymail.mac"], name: "Canary Mail" },
  { group: "email", ids: ["com.google.gmail"], name: "Gmail" },
  { group: "email", ids: ["com.basecamp.hey", "hey"], name: "HEY" },
  { group: "email", ids: ["evolution"], name: "Evolution" },
  { group: "email", ids: ["geary"], name: "Geary" },
  { group: "email", ids: ["mailspring"], name: "Mailspring" },
  {
    group: "developer-tools",
    ids: ["com.microsoft.vscode", "code"],
    name: "Visual Studio Code",
  },
  {
    group: "developer-tools",
    ids: ["com.microsoft.vscodeinsiders", "code - insiders"],
    name: "Visual Studio Code Insiders",
  },
  {
    group: "developer-tools",
    ids: ["com.todesktop.230313mzl4w4u92", "cursor"],
    name: "Cursor",
  },
  { group: "developer-tools", ids: ["dev.zed.zed", "zed"], name: "Zed" },
  { group: "developer-tools", ids: ["com.apple.dt.xcode"], name: "Xcode" },
  {
    group: "developer-tools",
    ids: ["com.jetbrains.intellij", "idea64", "jetbrains-idea"],
    name: "IntelliJ IDEA",
  },
  {
    group: "developer-tools",
    ids: ["com.jetbrains.pycharm", "pycharm64"],
    name: "PyCharm",
  },
  {
    group: "developer-tools",
    ids: ["com.jetbrains.webstorm", "webstorm64"],
    name: "WebStorm",
  },
  { group: "developer-tools", ids: ["com.jetbrains.goland"], name: "GoLand" },
  {
    group: "developer-tools",
    ids: ["com.jetbrains.rustrover"],
    name: "RustRover",
  },
  { group: "developer-tools", ids: ["com.jetbrains.clion"], name: "CLion" },
  {
    group: "developer-tools",
    ids: ["com.sublimetext.4", "sublime_text"],
    name: "Sublime Text",
  },
  {
    group: "developer-tools",
    ids: ["com.exafunction.windsurf", "windsurf"],
    name: "Windsurf",
  },
  { group: "developer-tools", ids: ["com.apple.terminal"], name: "Terminal" },
  { group: "developer-tools", ids: ["com.googlecode.iterm2"], name: "iTerm2" },
  {
    group: "developer-tools",
    ids: ["dev.warp.warp-stable", "warp"],
    name: "Warp",
  },
  {
    group: "developer-tools",
    ids: ["com.mitchellh.ghostty", "ghostty"],
    name: "Ghostty",
  },
  {
    group: "developer-tools",
    ids: ["net.kovidgoyal.kitty", "kitty"],
    name: "kitty",
  },
  {
    group: "developer-tools",
    ids: ["io.alacritty", "alacritty"],
    name: "Alacritty",
  },
  {
    group: "developer-tools",
    ids: ["windowsterminal"],
    name: "Windows Terminal",
  },
  {
    group: "developer-tools",
    ids: ["gnome-terminal-server"],
    name: "GNOME Terminal",
  },
  { group: "developer-tools", ids: ["konsole"], name: "Konsole" },
];

function resolve(
  group: (typeof BUILT_IN_GROUPS)[number],
  changes: AppGroupChanges
): AppGroup {
  const change = changes.groups[group.id];
  return {
    apps: BUILT_IN_APPS.filter((app) => app.group === group.id).map((app) => ({
      id: app.ids[0] ?? "",
      name: app.name,
    })),
    builtIn: true,
    groupType: group.groupType,
    id: group.id,
    name: group.name,
    style: change?.style ?? group.style,
  };
}

const other = () =>
  BUILT_IN_GROUPS.find((g) => g.id === OTHER_GROUP_ID) ??
  (BUILT_IN_GROUPS.at(-1) as (typeof BUILT_IN_GROUPS)[number]);

/** Every group in display order; Other comes last. */
export const appGroups = (changes: AppGroupChanges): AppGroup[] =>
  BUILT_IN_GROUPS.map((group) => resolve(group, changes));

/** Group `id`, or Other when there is no such group. */
export const groupById = (id: string, changes: AppGroupChanges): AppGroup =>
  resolve(BUILT_IN_GROUPS.find((g) => g.id === id) ?? other(), changes);

/** The group of an app by its id, then its name, then Other. */
export function groupForApp(
  id: string | null,
  name: string,
  changes: AppGroupChanges
): AppGroup {
  const lookup = (key: string) => {
    const lowered = key.trim().toLowerCase().replace(EXE, "");
    return BUILT_IN_APPS.find((app) => app.ids.includes(lowered))?.group;
  };
  const group = (id === null ? undefined : lookup(id)) ?? lookup(name);
  return groupById(group ?? OTHER_GROUP_ID, changes);
}

const EXE = /\.exe$/;

/** Mirrors `AppGroupChanges::update`. Back to a default leaves no difference. */
export function updateGroup(
  changes: AppGroupChanges,
  id: string,
  update: AppGroupUpdate
): AppGroupChanges {
  const group = BUILT_IN_GROUPS.find((g) => g.id === id);
  if (!group) {
    throw new IpcError("notFound", "That group no longer exists");
  }
  if (update.style === undefined) {
    return changes;
  }
  const groups = { ...changes.groups };
  if (update.style === group.style) {
    delete groups[id];
  } else {
    groups[id] = { ...groups[id], style: update.style };
  }
  return { ...changes, groups };
}

/** The per-category styles settings stored before App groups. */
export interface LegacyStyles {
  email?: WritingStyle;
  other?: WritingStyle;
  personal?: WritingStyle;
  work?: WritingStyle;
}

/** Mirrors `AppGroupChanges::adopt_legacy_styles`: Developer tools takes
 * Other's style, which code editors used before. */
export function adoptLegacyStyles(
  changes: AppGroupChanges,
  styles: LegacyStyles
): AppGroupChanges {
  const pairs: [string, WritingStyle | undefined][] = [
    ["personal-messages", styles.personal],
    ["work-messages", styles.work],
    ["email", styles.email],
    ["developer-tools", styles.other],
    [OTHER_GROUP_ID, styles.other],
  ];
  let next = changes;
  for (const [id, style] of pairs) {
    if (!(id in next.groups)) {
      next = updateGroup(next, id, { style: style ?? "formal" });
    }
  }
  return next;
}
