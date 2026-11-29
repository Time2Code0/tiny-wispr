import type {
  AppGroup,
  AppGroupChanges,
  AppGroupUpdate,
  AppRef,
  GroupChange,
  GroupType,
  WritingStyle,
} from "./types";

import { isLanguage } from "@/lib/languages";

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
  {
    group: "developer-tools",
    ids: ["com.t3tools.t3code", "t3 code", "t3code"],
    name: "T3 Code",
  },
  {
    group: "developer-tools",
    ids: ["com.anthropic.claudefordesktop", "claude"],
    name: "Claude",
  },
  {
    group: "developer-tools",
    ids: ["com.openai.chat", "chatgpt"],
    name: "ChatGPT",
  },
  {
    group: "developer-tools",
    ids: ["com.openai.codex", "codex"],
    name: "Codex",
  },
  { group: "developer-tools", ids: ["com.apple.terminal"], name: "Terminal" },
  { group: "developer-tools", ids: ["com.googlecode.iterm2"], name: "iTerm2" },
  {
    group: "developer-tools",
    ids: ["dev.warp.warp-stable", "warp", "dev.warp.warp"],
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
    ids: ["com.github.wez.wezterm", "wezterm-gui", "org.wezfurlong.wezterm"],
    name: "WezTerm",
  },
  {
    group: "developer-tools",
    ids: ["windowsterminal"],
    name: "Windows Terminal",
  },
  {
    group: "developer-tools",
    ids: ["powershell", "pwsh"],
    name: "PowerShell",
  },
  { group: "developer-tools", ids: ["cmd"], name: "Command Prompt" },
  {
    group: "developer-tools",
    ids: ["gnome-terminal-server"],
    name: "GNOME Terminal",
  },
  { group: "developer-tools", ids: ["konsole"], name: "Konsole" },
];

type BuiltInApp = (typeof BUILT_IN_APPS)[number];

const EXE = /\.exe$/;

/** Mirrors `app_key`: trimmed, lowercased, without `.exe`. */
export const appKey = (id: string) => id.trim().toLowerCase().replace(EXE, "");

const builtInApp = (key: string) =>
  BUILT_IN_APPS.find((app) => app.ids.includes(key));

/** The user's placement of a built-in app under any of its ids. */
const placementOf = (app: BuiltInApp, changes: AppGroupChanges) =>
  app.ids.map((id) => changes.apps[id]).find(Boolean);

function resolve(
  group: (typeof BUILT_IN_GROUPS)[number],
  changes: AppGroupChanges
): AppGroup {
  const change = changes.groups[group.id];
  const builtIn = BUILT_IN_APPS.filter(
    (app) => (placementOf(app, changes)?.group ?? app.group) === group.id
  ).map((app) => ({ id: app.ids[0] ?? "", name: app.name }));
  const placed = Object.entries(changes.apps)
    .filter(([key, p]) => p.group === group.id && !builtInApp(key))
    .map(([id, p]) => ({ id, name: p.name }))
    .sort((a, b) => (a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1));
  return {
    apps: group.id === OTHER_GROUP_ID ? [] : [...builtIn, ...placed],
    builtIn: true,
    groupType: group.groupType,
    id: group.id,
    name: group.name,
    style: change?.style ?? group.style,
    useProjectNames: change?.useProjectNames ?? true,
    writeIn: changes.writeIn?.[group.id] ?? null,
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

/** Mirrors `group_for_app`: the user's placement, then the built-in default,
 * then Other; the id first, then the name. */
export function groupForApp(
  id: string | null,
  name: string,
  changes: AppGroupChanges
): AppGroup {
  const lookup = (raw: string) => {
    const key = appKey(raw);
    if (!key) {
      return;
    }
    const known = builtInApp(key);
    return known
      ? (placementOf(known, changes)?.group ?? known.group)
      : changes.apps[key]?.group;
  };
  const group = (id === null ? undefined : lookup(id)) ?? lookup(name);
  return groupById(group ?? OTHER_GROUP_ID, changes);
}

/** Mirrors `app_id`: the id an app's App instructions are kept under, the
 * one its group lists it by. */
export function appId(
  id: string | null,
  name: string,
  changes: AppGroupChanges
): string | null {
  const known = (raw: string) => {
    const key = appKey(raw);
    const app = builtInApp(key);
    if (app) {
      return app.ids[0] ?? key;
    }
    return key && changes.apps[key] ? key : undefined;
  };
  const idKey = id === null ? "" : appKey(id);
  return (
    (idKey ? known(idKey) : undefined) ??
    known(name) ??
    (idKey || appKey(name) || null)
  );
}

const findGroup = (id: string) => {
  const group = BUILT_IN_GROUPS.find((g) => g.id === id);
  if (!group) {
    throw new IpcError("notFound", "That group no longer exists");
  }
  return group;
};

/** Mirrors `AppGroupChanges::place_app`: Other removes the app from its
 * group, and placing an app where it starts leaves no difference. */
export function placeApp(
  changes: AppGroupChanges,
  app: AppRef,
  groupId: string
): AppGroupChanges {
  findGroup(groupId);
  const key = appKey(app.id);
  if (!key) {
    throw new IpcError("invalidInput", "That app has no name or id");
  }
  const known = builtInApp(key);
  const apps = Object.fromEntries(
    Object.entries(changes.apps).filter(([k]) =>
      known ? !known.ids.includes(k) : k !== key
    )
  );
  if (groupId !== (known?.group ?? OTHER_GROUP_ID)) {
    const name = app.name.trim() || known?.name || app.id.trim();
    apps[known?.ids[0] ?? key] = { group: groupId, name };
  }
  return { ...changes, apps };
}

const RECENT_APPS = 20;

/** Mirrors `HistoryStore::recent_apps`; `apps` come newest first. An app
 * without an id goes by its name. */
export function recentApps(
  apps: readonly ({ id: string | null; name: string } | null)[]
): AppRef[] {
  const seen = new Set<string>();
  const recent: AppRef[] = [];
  for (const app of apps) {
    const name = app?.name.trim() ?? "";
    const id = app?.id?.trim() || name;
    if (id && !seen.has(appKey(id)) && recent.length < RECENT_APPS) {
      seen.add(appKey(id));
      recent.push({ id, name: name || id });
    }
  }
  return recent;
}

/** A stand-in for `app_icon`: a letter tile for built-in apps and none for
 * the rest, so both the icon and the placeholder show. */
export function mockIcon(id: string): string | null {
  const known = builtInApp(appKey(id));
  if (!known) {
    return null;
  }
  const letter = known.name.charAt(0).toUpperCase();
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#8a8a8a"/><text x="32" y="43" font-family="system-ui" font-size="30" font-weight="600" fill="#fff" text-anchor="middle">${letter}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/** `changes` with `writeIn`, left out when empty like the Rust side. */
function withWriteIn(
  changes: AppGroupChanges,
  writeIn: Record<string, string>
): AppGroupChanges {
  const { writeIn: _, ...rest } = changes;
  return Object.keys(writeIn).length === 0 ? rest : { ...rest, writeIn };
}

/** Mirrors `AppGroupChanges::restore_defaults`. */
export function restoreDefaults(changes: AppGroupChanges): AppGroupChanges {
  const writeIn = Object.fromEntries(
    Object.entries(changes.writeIn ?? {}).filter(
      ([id]) => !BUILT_IN_GROUPS.some((g) => g.id === id)
    )
  );
  return {
    ...withWriteIn(changes, writeIn),
    apps: Object.fromEntries(
      Object.entries(changes.apps).filter(([key]) => !builtInApp(key))
    ),
    groups: Object.fromEntries(
      Object.entries(changes.groups).filter(
        ([id]) => !BUILT_IN_GROUPS.some((g) => g.id === id)
      )
    ),
  };
}

/** Mirrors `AppGroupChanges::update`. Back to a default leaves no difference. */
export function updateGroup(
  changes: AppGroupChanges,
  id: string,
  update: AppGroupUpdate
): AppGroupChanges {
  const group = findGroup(id);
  const writeIn = { ...changes.writeIn };
  if (typeof update.writeIn === "string") {
    if (!isLanguage(update.writeIn)) {
      throw new IpcError(
        "invalidInput",
        "Tiny Wispr doesn't know that language"
      );
    }
    writeIn[id] = update.writeIn;
  } else if (update.writeIn === null) {
    delete writeIn[id];
  }
  const before = changes.groups[id];
  const style = update.style ?? before?.style;
  const useProjectNames = update.useProjectNames ?? before?.useProjectNames;
  const change: GroupChange = {
    ...(style === undefined || style === group.style ? {} : { style }),
    ...(useProjectNames === false ? { useProjectNames } : {}),
  };
  const groups = { ...changes.groups };
  if (Object.keys(change).length === 0) {
    delete groups[id];
  } else {
    groups[id] = change;
  }
  return { ...withWriteIn(changes, writeIn), groups };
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
