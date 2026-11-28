import { describe, expect, it } from "vitest";

import { migrateSettings } from "./mock";
import {
  appGroups,
  groupById,
  groupForApp,
  OTHER_GROUP_ID,
  updateGroup,
} from "./mock-groups";

const NONE = { groups: {} };

describe("mock app groups", () => {
  it.each([
    ["com.apple.MobileSMS", "Messages", "personal-messages"],
    ["Teams.exe", "Microsoft Teams", "work-messages"],
    ["com.apple.mail", "Mail", "email"],
    ["com.microsoft.VSCode", "Code", "developer-tools"],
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
});
