import type { AppGroupChanges, AppRef } from "./types";

import { afterEach, describe, expect, it, vi } from "vitest";

import {
  appGroups,
  createGroup,
  deleteGroup,
  groupById,
  groupForApp,
  placeApp,
  restoreDefaults,
  updateGroup,
} from "./mock-groups";
import { OTHER_GROUP_ID } from "./types";

const NONE: AppGroupChanges = { apps: {}, groups: {} };
const SLACK = { id: "com.tinyspeck.slackmacgap", name: "Slack" };
const NOTES = { id: "com.apple.notes", name: "Notes" };
const MAIL = { id: "com.apple.mail", name: "Mail" };

const groupOf = (app: AppRef, changes: AppGroupChanges) =>
  groupForApp(app.id, app.name, changes).id;
const ids = (changes: AppGroupChanges) => appGroups(changes).map((g) => g.id);

describe("mock custom app groups", () => {
  it("creates groups before Other with ids that are never reused", () => {
    let changes = createGroup(NONE, "  Notes apps ", "writing", "casual");
    const [, , , , created] = appGroups(changes);
    expect(created).toMatchObject({
      builtIn: false,
      groupType: "writing",
      id: "group-1",
      name: "Notes apps",
      style: "casual",
    });
    changes = placeApp(changes, NOTES, "group-1");
    changes = placeApp(changes, SLACK, "group-1");
    expect(groupById("group-1", changes).apps.map((a) => a.name)).toEqual([
      "Slack",
      "Notes",
    ]);
    changes = createGroup(changes, "B", "developer", "formal");
    changes = deleteGroup(changes, "group-2");
    changes = createGroup(changes, "C", "email", "formal");
    expect(ids(changes).slice(4)).toEqual(["group-1", "group-3", "other"]);
  });

  const withCustom = createGroup(NONE, "Notes apps", "writing", "formal");
  const long = "x".repeat(41);
  it.each([
    ["email", "", "Enter a name for the group"],
    ["email", "   ", "Enter a name for the group"],
    ["email", long, "Use 40 characters or fewer"],
    ["email", "é".repeat(40), null],
    ["email", "work messages", "There's already a group with that name"],
    ["email", " NOTES APPS ", "There's already a group with that name"],
    ["email", "other", "There's already a group with that name"],
    ["email", "Email", null],
    ["group-1", "notes Apps", null],
    ["group-1", "Email", "There's already a group with that name"],
    [OTHER_GROUP_ID, "Everything else", "Other can't be renamed or deleted"],
    ["nope", "Nope", "That group no longer exists"],
  ])("renaming %s to %j: %s", (id, name, error) => {
    const rename = () => updateGroup(withCustom, id, { name });
    if (error === null) {
      expect(groupById(id, rename()).name).toBe(name.trim());
    } else {
      expect(rename).toThrow(error);
    }
  });

  it("checks names of new groups", () => {
    expect(() => createGroup(NONE, "", "writing", "formal")).toThrow(
      "Enter a name for the group"
    );
    expect(() =>
      createGroup(NONE, "Developer Tools", "writing", "formal")
    ).toThrow("There's already a group with that name");
  });

  it("stores renames and type changes as differences", () => {
    let changes = updateGroup(NONE, "email", { name: " Mail " });
    changes = updateGroup(changes, OTHER_GROUP_ID, { groupType: "messages" });
    expect(changes.groups).toEqual({
      email: { name: "Mail" },
      other: { groupType: "messages" },
    });
    changes = updateGroup(changes, "email", { name: "Email" });
    changes = updateGroup(changes, OTHER_GROUP_ID, { groupType: "writing" });
    expect(changes.groups).toEqual({});
  });

  it("can't delete Other", () => {
    expect(() => deleteGroup(NONE, OTHER_GROUP_ID)).toThrow(
      "Other can't be renamed or deleted"
    );
  });

  it.each([
    ["email", MAIL, null, OTHER_GROUP_ID],
    ["email", SLACK, "email", OTHER_GROUP_ID],
    ["email", NOTES, "email", OTHER_GROUP_ID],
    ["email", SLACK, null, "work-messages"],
    ["email", MAIL, "work-messages", "work-messages"],
    ["email", NOTES, "developer-tools", "developer-tools"],
    ["group-1", SLACK, "group-1", OTHER_GROUP_ID],
    ["group-1", NOTES, "group-1", OTHER_GROUP_ID],
    ["group-1", MAIL, null, "email"],
  ])(
    "deleting %s with %o placed in %s leaves it in %s",
    (deleted, app, placed, expected) => {
      let changes = createGroup(NONE, "Mine", "writing", "formal");
      if (placed) {
        changes = placeApp(changes, app, placed);
      }
      changes = deleteGroup(changes, deleted);
      expect(groupOf(app, changes)).toBe(expected);
      expect(ids(changes)).not.toContain(deleted);
      expect(() => deleteGroup(changes, deleted)).toThrow(
        "That group no longer exists"
      );
      expect(() => placeApp(changes, app, deleted)).toThrow(
        "That group no longer exists"
      );
    }
  );

  it("restores deleted groups and keeps the user's own", () => {
    let changes = updateGroup(NONE, "work-messages", { name: "Team" });
    changes = deleteGroup(changes, "email");
    changes = createGroup(changes, "Email", "email", "casual");
    changes = placeApp(changes, NOTES, "group-1");
    changes = placeApp(changes, MAIL, "group-1");
    changes = restoreDefaults(changes);
    expect(appGroups(changes).map((g) => g.name)).toEqual([
      "Personal messages",
      "Work messages",
      "Email",
      "Developer tools",
      "Email 2",
      "Other",
    ]);
    expect(groupOf(MAIL, changes)).toBe("group-1");
    expect(groupOf(NOTES, changes)).toBe("group-1");
  });

  it("sends an app the saved changes never mention to its default group", () => {
    const changes: AppGroupChanges = {
      apps: {
        "com.microsoft.teams2": {
          group: "personal-messages",
          name: "Microsoft Teams",
        },
      },
      groups: { email: { deleted: true }, "work-messages": { name: "Team" } },
    };
    expect(groupOf({ id: "slack", name: "Slack" }, changes)).toBe(
      "work-messages"
    );
    expect(groupOf({ id: "thunderbird", name: "Thunderbird" }, changes)).toBe(
      OTHER_GROUP_ID
    );
    expect(
      groupOf({ id: "com.microsoft.teams2", name: "Microsoft Teams" }, changes)
    ).toBe("personal-messages");
  });
});

describe("mock group commands", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("deleting a group removes its instructions; restoring keeps them", async () => {
    vi.stubGlobal("window", { location: { pathname: "/index.html" } });
    const { createMockBackend } = await import("./mock");
    const backend = createMockBackend();
    const work = { id: "work-messages", kind: "group" } as const;
    const personal = { id: "personal-messages", kind: "group" } as const;
    await backend.invoke("set_instructions", { scope: work, text: "Short." });
    await backend.invoke("set_instructions", { scope: personal, text: "Hi." });
    await backend.invoke("delete_app_group", { id: "work-messages" });
    await backend.invoke("restore_default_groups", undefined);
    expect(
      await backend.invoke("get_instructions", { scope: work })
    ).toMatchObject({
      text: "",
    });
    expect(
      await backend.invoke("get_instructions", { scope: personal })
    ).toMatchObject({ text: "Hi." });
    const groups = await backend.invoke("create_app_group", {
      groupType: "writing",
      name: "Notes apps",
      style: "casual",
    });
    expect(groups.map((g) => g.name)).toContain("Notes apps");
    await expect(
      backend.invoke("delete_app_group", { id: OTHER_GROUP_ID })
    ).rejects.toThrow("Other can't be renamed or deleted");
  });
});
