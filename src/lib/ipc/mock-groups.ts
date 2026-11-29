import type {
  AppGroup,
  AppGroupChanges,
  AppGroupUpdate,
  AppRef,
  CustomGroup,
  GroupChange,
  GroupType,
  RecentApp,
  WritingStyle,
} from "./types";

import { isLanguage } from "@/lib/languages";

import { IpcError } from "./errors";
import { MAX_GROUP_NAME_CHARS } from "./types";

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

const builtInGroup = (id: string) => BUILT_IN_GROUPS.find((g) => g.id === id);
const customGroups = (changes: AppGroupChanges) => changes.custom ?? [];

/** Mirrors `exists`: Other, a built-in group the user didn't delete, or one
 * they created. */
const exists = (id: string, changes: AppGroupChanges) => {
  if (id === OTHER_GROUP_ID) {
    return true;
  }
  return builtInGroup(id)
    ? changes.groups[id]?.deleted !== true
    : customGroups(changes).some((g) => g.id === id);
};

/** Mirrors `default_group`: a built-in app's group, or Other when the user
 * deleted it. */
const defaultGroup = (app: BuiltInApp, changes: AppGroupChanges) =>
  exists(app.group, changes) ? app.group : OTHER_GROUP_ID;

const groupOfBuiltIn = (app: BuiltInApp, changes: AppGroupChanges) =>
  placementOf(app, changes)?.group ?? defaultGroup(app, changes);

function withApps(group: AppGroup, changes: AppGroupChanges): AppGroup {
  if (group.id === OTHER_GROUP_ID) {
    return group;
  }
  const builtIn = BUILT_IN_APPS.filter(
    (app) => groupOfBuiltIn(app, changes) === group.id
  ).map((app) => ({ id: app.ids[0] ?? "", name: app.name }));
  const placed = Object.entries(changes.apps)
    .filter(([key, p]) => p.group === group.id && !builtInApp(key))
    .map(([id, p]) => ({ id, name: p.name }))
    .sort((a, b) => (a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1));
  return { ...group, apps: [...builtIn, ...placed] };
}

function resolve(id: string, changes: AppGroupChanges): AppGroup | undefined {
  if (!exists(id, changes)) {
    return;
  }
  const builtIn = builtInGroup(id);
  if (builtIn) {
    const change = changes.groups[id];
    return withApps(
      {
        apps: [],
        builtIn: true,
        groupType: change?.groupType ?? builtIn.groupType,
        id,
        name: change?.name ?? builtIn.name,
        style: change?.style ?? builtIn.style,
        useProjectNames: change?.useProjectNames ?? true,
        writeIn: changes.writeIn?.[id] ?? null,
      },
      changes
    );
  }
  const custom = customGroups(changes).find((g) => g.id === id);
  return (
    custom &&
    withApps(
      {
        apps: [],
        builtIn: false,
        groupType: custom.groupType,
        id,
        name: custom.name,
        style: custom.style,
        useProjectNames: custom.useProjectNames ?? true,
        writeIn: changes.writeIn?.[id] ?? null,
      },
      changes
    )
  );
}

/** Every group in display order: the built-in groups, the user's own
 * groups, then Other. */
export const appGroups = (changes: AppGroupChanges): AppGroup[] =>
  [
    ...BUILT_IN_GROUPS.map((g) => g.id).filter((id) => id !== OTHER_GROUP_ID),
    ...customGroups(changes).map((g) => g.id),
    OTHER_GROUP_ID,
  ]
    .map((id) => resolve(id, changes))
    .filter((g): g is AppGroup => g !== undefined);

/** Group `id`, or Other when there is no such group. */
export const groupById = (id: string, changes: AppGroupChanges): AppGroup =>
  resolve(id, changes) ?? (resolve(OTHER_GROUP_ID, changes) as AppGroup);

/** Mirrors `group_for_app`: the user's placement, then the built-in default
 * (unless that group was deleted), then Other; the id first, then the name. */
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
    return known ? groupOfBuiltIn(known, changes) : changes.apps[key]?.group;
  };
  const group = (id === null ? undefined : lookup(id)) ?? lookup(name);
  return groupById(group ?? OTHER_GROUP_ID, changes);
}

/** Mirrors `instructed_apps`: the apps with App instructions, named from the
 * built-in table, the user's placement or the apps dictated into, with the
 * group each is in now. */
export function instructedApps(
  ids: readonly string[],
  recent: readonly AppRef[],
  changes: AppGroupChanges
): RecentApp[] {
  const nameOf = (id: string) =>
    builtInApp(id)?.name ??
    changes.apps[id]?.name ??
    recent.find((app) => appKey(app.id) === id || appKey(app.name) === id)
      ?.name ??
    id;
  return ids.map((id) => {
    const name = nameOf(id);
    return { groupId: groupForApp(id, name, changes).id, id, name };
  });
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

const notFound = () => new IpcError("notFound", "That group no longer exists");
const invalid = (message: string) => new IpcError("invalidInput", message);

const sameName = (a: string, b: string) =>
  a.trim().toLowerCase() === b.trim().toLowerCase();

/** Mirrors `check_name`: trimmed, not empty, not too long, and no other
 * group has it. */
function checkName(
  changes: AppGroupChanges,
  name: string,
  except: string | null
): string {
  const trimmed = name.trim();
  if (!trimmed) {
    throw invalid("Enter a name for the group");
  }
  if ([...trimmed].length > MAX_GROUP_NAME_CHARS) {
    throw invalid("Use 40 characters or fewer");
  }
  if (
    appGroups(changes).some((g) => g.id !== except && sameName(g.name, trimmed))
  ) {
    throw invalid("There's already a group with that name");
  }
  return trimmed;
}

/** Mirrors `AppGroupChanges::place_app`: Other removes the app from its
 * group, and placing an app where it starts leaves no difference. */
export function placeApp(
  changes: AppGroupChanges,
  app: AppRef,
  groupId: string
): AppGroupChanges {
  if (!exists(groupId, changes)) {
    throw notFound();
  }
  const key = appKey(app.id);
  if (!key) {
    throw invalid("That app has no name or id");
  }
  const known = builtInApp(key);
  const apps = Object.fromEntries(
    Object.entries(changes.apps).filter(([k]) =>
      known ? !known.ids.includes(k) : k !== key
    )
  );
  if (groupId !== (known ? defaultGroup(known, changes) : OTHER_GROUP_ID)) {
    const name = app.name.trim() || known?.name || app.id.trim();
    apps[known?.ids[0] ?? key] = { group: groupId, name };
  }
  return { ...changes, apps };
}

/** Mirrors `AppGroupChanges::create_group`; the new group's id is the last
 * one in `custom`. */
export function createGroup(
  changes: AppGroupChanges,
  name: string,
  groupType: GroupType,
  style: WritingStyle
): AppGroupChanges {
  const checked = checkName(changes, name, null);
  const lastCustomId = (changes.lastCustomId ?? 0) + 1;
  const group: CustomGroup = {
    groupType,
    id: `group-${lastCustomId}`,
    name: checked,
    style,
  };
  return {
    ...changes,
    custom: [...customGroups(changes), group],
    lastCustomId,
  };
}

/** Mirrors `AppGroupChanges::delete_group`: its apps go to Other, built-in
 * apps the user moved there included. Other can't be deleted. */
export function deleteGroup(
  changes: AppGroupChanges,
  id: string
): AppGroupChanges {
  if (id === OTHER_GROUP_ID) {
    throw invalid("Other can't be renamed or deleted");
  }
  if (!exists(id, changes)) {
    throw notFound();
  }
  const next: AppGroupChanges = builtInGroup(id)
    ? { ...changes, groups: { ...changes.groups, [id]: { deleted: true } } }
    : { ...changes, custom: customGroups(changes).filter((g) => g.id !== id) };
  const apps: AppGroupChanges["apps"] = {};
  for (const [key, placed] of Object.entries(changes.apps)) {
    if (placed.group !== id) {
      apps[key] = placed;
      continue;
    }
    const known = builtInApp(key);
    if (known && defaultGroup(known, next) !== OTHER_GROUP_ID) {
      apps[key] = { ...placed, group: OTHER_GROUP_ID };
    }
  }
  const { [id]: _, ...writeIn } = changes.writeIn ?? {};
  return withWriteIn({ ...next, apps }, writeIn);
}

/** `changes` with `writeIn`, left out when empty like the Rust side. */
function withWriteIn(
  changes: AppGroupChanges,
  writeIn: Record<string, string>
): AppGroupChanges {
  const { writeIn: _, ...rest } = changes;
  return Object.keys(writeIn).length === 0 ? rest : { ...rest, writeIn };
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

/** Mirrors `AppGroupChanges::restore_defaults`: deleted built-in groups
 * come back, the user's own groups and apps stay, and a created group named
 * like a built-in one gets a number after its name. */
export function restoreDefaults(changes: AppGroupChanges): AppGroupChanges {
  const writeIn = Object.fromEntries(
    Object.entries(changes.writeIn ?? {}).filter(([id]) => !builtInGroup(id))
  );
  return withWriteIn(restoreGroupsAndApps(changes), writeIn);
}

function restoreGroupsAndApps(changes: AppGroupChanges): AppGroupChanges {
  const custom = [...customGroups(changes)];
  custom.forEach((group, i) => {
    if (!BUILT_IN_GROUPS.some((g) => sameName(g.name, group.name))) {
      return;
    }
    const taken = (candidate: string) =>
      BUILT_IN_GROUPS.some((g) => sameName(g.name, candidate)) ||
      custom.some((g, j) => j !== i && sameName(g.name, candidate));
    let n = 2;
    while (taken(`${group.name} ${n}`)) {
      n += 1;
    }
    custom[i] = { ...group, name: `${group.name} ${n}` };
  });
  return {
    ...changes,
    apps: Object.fromEntries(
      Object.entries(changes.apps).filter(
        ([key, placed]) => !(builtInApp(key) && builtInGroup(placed.group))
      )
    ),
    ...(changes.custom ? { custom } : {}),
    groups: Object.fromEntries(
      Object.entries(changes.groups).filter(([id]) => !builtInGroup(id))
    ),
  };
}

function updateCustom(
  custom: CustomGroup,
  name: string | undefined,
  update: AppGroupUpdate
): CustomGroup {
  const { useProjectNames: _, ...rest } = custom;
  const keep = update.useProjectNames ?? custom.useProjectNames;
  return {
    ...rest,
    groupType: update.groupType ?? custom.groupType,
    name: name ?? custom.name,
    style: update.style ?? custom.style,
    ...(keep === false ? { useProjectNames: false } : {}),
  };
}

/** The fields of `merged` that differ from built-in group `group`. */
function differences(
  group: (typeof BUILT_IN_GROUPS)[number],
  merged: GroupChange
): GroupChange {
  const change: GroupChange = {};
  if (merged.name !== undefined && merged.name !== group.name) {
    change.name = merged.name;
  }
  if (merged.groupType !== undefined && merged.groupType !== group.groupType) {
    change.groupType = merged.groupType;
  }
  if (merged.style !== undefined && merged.style !== group.style) {
    change.style = merged.style;
  }
  if (merged.useProjectNames === false) {
    change.useProjectNames = false;
  }
  return change;
}

/** Mirrors `AppGroupChanges::update`. Other can't be renamed; back to a
 * default leaves no difference; a refused field changes nothing. */
export function updateGroup(
  changes: AppGroupChanges,
  id: string,
  update: AppGroupUpdate
): AppGroupChanges {
  const next = updateGroupSettings(changes, id, update);
  if (update.writeIn === undefined) {
    return next;
  }
  if (update.writeIn !== null && !isLanguage(update.writeIn)) {
    throw invalid("Tiny Wispr doesn't know that language");
  }
  const { [id]: _, ...writeIn } = next.writeIn ?? {};
  return withWriteIn(
    next,
    update.writeIn === null ? writeIn : { ...writeIn, [id]: update.writeIn }
  );
}

function updateGroupSettings(
  changes: AppGroupChanges,
  id: string,
  update: AppGroupUpdate
): AppGroupChanges {
  if (!exists(id, changes)) {
    throw notFound();
  }
  if (update.name !== undefined && id === OTHER_GROUP_ID) {
    throw invalid("Other can't be renamed or deleted");
  }
  const name =
    update.name === undefined ? undefined : checkName(changes, update.name, id);
  const custom = customGroups(changes).find((g) => g.id === id);
  if (custom) {
    return {
      ...changes,
      custom: customGroups(changes).map((g) =>
        g.id === id ? updateCustom(custom, name, update) : g
      ),
    };
  }
  const group = builtInGroup(id);
  if (!group) {
    throw notFound();
  }
  const before = changes.groups[id];
  const change = differences(group, {
    groupType: update.groupType ?? before?.groupType,
    name: name ?? before?.name,
    style: update.style ?? before?.style,
    useProjectNames: update.useProjectNames ?? before?.useProjectNames,
  });
  const { [id]: _, ...groups } = changes.groups;
  return Object.keys(change).length === 0
    ? { ...changes, groups }
    : { ...changes, groups: { ...groups, [id]: change } };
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
