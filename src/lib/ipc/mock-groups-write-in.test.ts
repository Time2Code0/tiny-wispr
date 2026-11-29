import type { AppGroupChanges } from "./types";

import { describe, expect, it } from "vitest";

import {
  appGroups,
  createGroup,
  deleteGroup,
  groupById,
  groupForApp,
  restoreDefaults,
  updateGroup,
} from "./mock-groups";
import { OTHER_GROUP_ID } from "./types";

const NONE: AppGroupChanges = { apps: {}, groups: {} };
const SLACK = { id: "com.tinyspeck.slackmacgap", name: "Slack" };

describe("mock write in", () => {
  it("is the spoken language until a group chooses one", () => {
    expect(appGroups(NONE).every((g) => g.writeIn === null)).toBe(true);
    const english = updateGroup(NONE, "work-messages", { writeIn: "en" });
    expect(groupForApp(SLACK.id, SLACK.name, english).writeIn).toBe("en");
    expect(groupById(OTHER_GROUP_ID, english).writeIn).toBeNull();
    expect(english.writeIn).toEqual({ "work-messages": "en" });

    const styled = updateGroup(english, "work-messages", { style: "casual" });
    expect(groupById("work-messages", styled).writeIn).toBe("en");

    const spoken = updateGroup(styled, "work-messages", { writeIn: null });
    expect(groupById("work-messages", spoken).writeIn).toBeNull();
    expect(spoken.writeIn ?? {}).toEqual({});
  });

  it("takes only known languages", () => {
    expect(() => updateGroup(NONE, "email", { writeIn: "xx" })).toThrow(
      "Tiny Wispr doesn't know that language"
    );
  });

  it("goes back to the spoken language when built-in groups are restored", () => {
    const changes = updateGroup(NONE, OTHER_GROUP_ID, { writeIn: "de" });
    expect(
      groupById(OTHER_GROUP_ID, restoreDefaults(changes)).writeIn
    ).toBeNull();
  });

  it("works for custom groups and is dropped with the group", () => {
    const created = createGroup(NONE, "Clients", "email", "formal");
    const id = appGroups(created).find((g) => g.name === "Clients")?.id ?? "";
    const french = updateGroup(created, id, { writeIn: "fr" });
    expect(groupById(id, french).writeIn).toBe("fr");
    expect(groupById(id, restoreDefaults(french)).writeIn).toBe("fr");
    expect(deleteGroup(french, id).writeIn).toBeUndefined();
  });
});
