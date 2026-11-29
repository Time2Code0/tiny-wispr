import { describe, expect, it } from "vitest";

import { approximatePolish, modelTimeLimitMs } from "./mock-text";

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

describe("mock language model time limit", () => {
  it.each([
    [0, 20_000],
    [100, 20_000],
    [150, 25_000],
    [200, 30_000],
    [1100, 120_000],
  ])("gives %i words %i ms, as the app does", (words, ms) => {
    expect(modelTimeLimitMs(words)).toBe(ms);
  });
});
