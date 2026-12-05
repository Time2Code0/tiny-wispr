import type { AppGroupChanges } from "./types";

import { describe, expect, it } from "vitest";

import { migrateSettings } from "./mock";
import {
  appGroups,
  appId,
  groupById,
  groupForApp,
  instructedApps,
  mockIcon,
  placeApp,
  recentApps,
  restoreDefaults,
  updateGroup,
} from "./mock-groups";
import { OTHER_GROUP_ID } from "./types";

const NONE: AppGroupChanges = { apps: {}, groups: {} };

const SLACK = { id: "com.tinyspeck.slackmacgap", name: "Slack" };
const NOTES = { id: "com.apple.Notes", name: "Notes" };
const MAIL = { id: "com.apple.mail", name: "Mail" };

const names = (changes: AppGroupChanges, id: string) =>
  groupById(id, changes).apps.map((app) => app.name);

describe("mock app groups", () => {
  it.each([
    ["com.apple.MobileSMS", "Messages", "personal-messages"],
    ["Teams.exe", "Microsoft Teams", "work-messages"],
    ["com.apple.mail", "Mail", "email"],
    ["com.microsoft.VSCode", "Code", "developer-tools"],
    ["com.t3tools.t3code", "T3 Code", "developer-tools"],
    ["com.anthropic.claudefordesktop", "Claude", "developer-tools"],
    ["ChatGPT.exe", "ChatGPT", "developer-tools"],
    ["com.openai.codex", "Codex", "developer-tools"],
    ["pwsh.exe", "PowerShell", "developer-tools"],
    ["com.apple.Notes", "Notes", OTHER_GROUP_ID],
    ["com.example.unknown", "Outlook", "email"],
    [null, "Some App", OTHER_GROUP_ID],
  ] as const)("%s (%s) is in %s", (id, name, expected) => {
    expect(groupForApp(id, name, NONE).id).toBe(expected);
  });

  it("lists the built-in groups with Other last and without apps", () => {
    const groups = appGroups(NONE);
    expect(groups.map((g) => [g.name, g.groupType])).toEqual([
      ["Personal messages", "messages"],
      ["Work messages", "messages"],
      ["Email", "email"],
      ["Developer tools", "developer"],
      ["Other", "writing"],
    ]);
    expect(groups.at(-1)?.apps).toEqual([]);
    expect(groups[1]?.apps).toContainEqual({
      id: "com.tinyspeck.slackmacgap",
      name: "Slack",
    });
  });

  it("allows every style in every group and stores only differences", () => {
    for (const group of appGroups(NONE)) {
      for (const style of ["casual", "veryCasual", "excited"] as const) {
        const changes = updateGroup(NONE, group.id, { style });
        expect(groupById(group.id, changes).style).toBe(style);
      }
      expect(updateGroup(NONE, group.id, { style: "formal" })).toEqual(NONE);
    }
    expect(() => updateGroup(NONE, "gone", { style: "casual" })).toThrow(
      "That group no longer exists"
    );
  });

  it("turns project file names off per group and back on", () => {
    expect(groupById("developer-tools", NONE).useProjectNames).toBe(true);
    const off = updateGroup(NONE, "developer-tools", {
      useProjectNames: false,
    });
    expect(off.groups["developer-tools"]).toEqual({ useProjectNames: false });
    expect(groupById("developer-tools", off).useProjectNames).toBe(false);
    const styled = updateGroup(off, "developer-tools", { style: "casual" });
    expect(updateGroup(styled, "developer-tools", { style: "formal" })).toEqual(
      off
    );
    expect(
      updateGroup(off, "developer-tools", { useProjectNames: true })
    ).toEqual(NONE);
  });

  it("moves styles from before App groups into the matching groups", () => {
    const settings = migrateSettings(
      {
        sounds: false,
        styles: { other: "excited", personal: "veryCasual", work: "casual" },
      },
      "macos"
    );
    expect(settings.sounds).toBe(false);
    expect("styles" in settings).toBe(false);
    expect(appGroups(settings.appGroups).map((g) => [g.id, g.style])).toEqual([
      ["personal-messages", "veryCasual"],
      ["work-messages", "casual"],
      ["email", "formal"],
      ["developer-tools", "excited"],
      ["other", "excited"],
    ]);
  });

  describe("placements", () => {
    let changes = NONE;
    changes = placeApp(changes, SLACK, "personal-messages");
    changes = placeApp(changes, NOTES, "work-messages");
    changes = placeApp(changes, MAIL, OTHER_GROUP_ID);

    it.each([
      ["com.tinyspeck.slackmacgap", "Slack", "personal-messages"],
      ["slack.exe", "Slack", "personal-messages"],
      ["COM.APPLE.NOTES", "Notes", "work-messages"],
      ["com.apple.mail", "Mail", OTHER_GROUP_ID],
      ["com.microsoft.teams2", "Microsoft Teams", "work-messages"],
      ["org.mozilla.firefox", "Firefox", OTHER_GROUP_ID],
    ] as const)("%s (%s) resolves to %s", (id, name, expected) => {
      expect(groupForApp(id, name, changes).id).toBe(expected);
    });

    it("lists each app in one group", () => {
      expect(names(changes, "personal-messages")).toContain("Slack");
      expect(names(changes, "work-messages")).not.toContain("Slack");
      expect(names(changes, "work-messages")).toContain("Notes");
      expect(names(changes, "email")).not.toContain("Mail");
      expect(names(changes, OTHER_GROUP_ID)).toEqual([]);
      const listed = appGroups(changes).flatMap((g) => g.apps.map((a) => a.id));
      expect(new Set(listed).size).toBe(listed.length);
    });

    it("stores only differences", () => {
      expect(changes.apps).toEqual({
        "com.apple.mail": { group: OTHER_GROUP_ID, name: "Mail" },
        "com.apple.notes": { group: "work-messages", name: "Notes" },
        "com.tinyspeck.slackmacgap": {
          group: "personal-messages",
          name: "Slack",
        },
      });
      let back = placeApp(NONE, { id: "slack", name: "Slack" }, "email");
      back = placeApp(back, NOTES, "email");
      back = placeApp(back, SLACK, "work-messages");
      back = placeApp(back, NOTES, OTHER_GROUP_ID);
      expect(back).toEqual(NONE);
      expect(() => placeApp(NONE, NOTES, "gone")).toThrow(
        "That group no longer exists"
      );
      expect(() => placeApp(NONE, { id: " ", name: "" }, "email")).toThrow(
        "That app has no name or id"
      );
    });

    it("keeps a placement stored under another id of a built-in app", () => {
      const saved: AppGroupChanges = {
        apps: { slack: { group: "email", name: "Slack" } },
        groups: {},
      };
      expect(groupForApp(SLACK.id, "Slack", saved).id).toBe("email");
      expect(groupForApp("com.electron.zulip", "Zulip", saved).id).toBe(
        "work-messages"
      );
      expect(names(saved, "email")).toContain("Slack");
    });

    it("restores built-in groups and apps and keeps the user's own apps", () => {
      let all = updateGroup(changes, "work-messages", { style: "casual" });
      all = updateGroup(all, OTHER_GROUP_ID, { style: "excited" });
      expect(restoreDefaults(all)).toEqual(
        placeApp(NONE, NOTES, "work-messages")
      );
    });
  });

  it("fills in placements missing from settings saved before them", () => {
    const settings = migrateSettings(
      { appGroups: { groups: {} } as unknown as AppGroupChanges },
      "macos"
    );
    expect(settings.appGroups).toEqual(NONE);
  });

  it("offers recent apps newest first, each once", () => {
    const older = Array.from({ length: 30 }, (_, i) => ({
      id: `old.${i}`,
      name: "Old",
    }));
    const apps = recentApps([
      { id: "COM.APPLE.NOTES", name: "Notes" },
      { id: null, name: " " },
      null,
      { id: null, name: "Gedit" },
      SLACK,
      NOTES,
      SLACK,
      ...older,
    ]);
    expect(apps.slice(0, 3)).toEqual([
      { id: "COM.APPLE.NOTES", name: "Notes" },
      { id: "Gedit", name: "Gedit" },
      SLACK,
    ]);
    expect(apps).toHaveLength(20);
  });

  it("has icons for built-in apps only", () => {
    expect(mockIcon("slack")?.startsWith("data:image/svg+xml,")).toBe(true);
    expect(mockIcon(NOTES.id)).toBeNull();
  });
});

describe("mock instructed apps", () => {
  it("names each app and says which group it is in, as instructed_apps does", () => {
    const changes = placeApp(NONE, MAIL, "other");
    const ids = ["com.apple.mail", "com.example.notebook", "org.example.gone"];
    const recent = [{ id: "com.example.Notebook", name: "Notebook" }];
    expect(instructedApps(ids, recent, changes)).toEqual([
      { groupId: "other", id: "com.apple.mail", name: "Mail" },
      { groupId: "other", id: "com.example.notebook", name: "Notebook" },
      { groupId: "other", id: "org.example.gone", name: "org.example.gone" },
    ]);
    expect(instructedApps(["com.apple.mail"], [], NONE)[0]?.groupId).toBe(
      "email"
    );
  });
});

describe("mock app ids", () => {
  it("gives an app one id however it reports itself, as app_id does", () => {
    const none: AppGroupChanges = { apps: {}, groups: {} };
    expect(appId("com.apple.mail", "Mail", none)).toBe("com.apple.mail");
    expect(appId(" com.apple.Mail ", "Mail", none)).toBe("com.apple.mail");
    expect(appId("code", "Code", none)).toBe("com.microsoft.vscode");
    expect(appId("Notes.exe", "Notes", none)).toBe("notes");
    expect(appId(null, "Visual Studio Code", none)).toBe("visual studio code");
    expect(appId("", "Notes", none)).toBe("notes");
    expect(appId(null, " ", none)).toBeNull();
    const placed = placeApp(
      none,
      { id: "Scrivener", name: "Scrivener" },
      "email"
    );
    expect(appId("com.lit.scrivener", "Scrivener", placed)).toBe("scrivener");
  });
});
