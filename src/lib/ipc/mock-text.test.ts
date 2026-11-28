import { describe, expect, it } from "vitest";

import { approximatePolish } from "./mock-text";

describe("mock test_polish", () => {
  it.each([
    ["formal", "writing", "Thanks for the update."],
    ["casual", "messages", "Thanks for the update"],
    ["casual", "email", "Thanks for the update."],
    ["casual", "developer", "Thanks for the update."],
    ["veryCasual", "email", "thanks for the update"],
    ["excited", "messages", "Thanks for the update!"],
  ] as const)("%s in %s", (style, groupType, expected) => {
    expect(
      approximatePolish("  thanks for  the update ", "medium", style, groupType)
    ).toBe(expected);
  });

  it("leaves text alone without cleanup", () => {
    expect(approximatePolish("um hi", "none", "formal", "writing")).toBe(
      "um hi"
    );
  });
});
