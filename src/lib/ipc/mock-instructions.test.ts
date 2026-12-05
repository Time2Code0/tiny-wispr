import { describe, expect, it } from "vitest";

import {
  createInstructionsFiles,
  instructionsFileName,
  limitInstructions,
} from "./mock-instructions";

describe("limitInstructions", () => {
  it("keeps text up to the limit", () => {
    expect(limitInstructions("British spelling.")).toEqual({
      text: "British spelling.",
      truncated: false,
    });
    const exact = "ä".repeat(1000);
    expect(limitInstructions(exact)).toEqual({ text: exact, truncated: false });
  });

  it("cuts longer text at 1,000 characters, counting each emoji once", () => {
    const cut = limitInstructions(`${"😀".repeat(1000)}rest`);
    expect(Array.from(cut.text)).toHaveLength(1000);
    expect(cut.text.endsWith("😀")).toBe(true);
    expect(cut.truncated).toBe(true);
  });
});

describe("instructionsFileName", () => {
  it("gives each layer its own file, as the app does", () => {
    expect(instructionsFileName({ kind: "user" })).toBe("user.md");
    expect(instructionsFileName({ id: "work-chats", kind: "group" })).toBe(
      "groups/work-chats.md"
    );
    expect(instructionsFileName({ id: "com.apple.mail", kind: "app" })).toBe(
      "apps/com.apple.mail.md"
    );
    expect(instructionsFileName({ id: "../user", kind: "app" })).toBe(
      "apps/%2E.%2Fuser.md"
    );
    expect(instructionsFileName({ id: "a b", kind: "group" })).toBe(
      "groups/a%20b.md"
    );
  });
});

describe("createInstructionsFiles", () => {
  it("reads back what was saved, cut at the limit, and forgets empty text", () => {
    const files = createInstructionsFiles();
    const user = { kind: "user" } as const;
    expect(files.read(user)).toEqual({ text: "", truncated: false });
    expect(files.write(user, "- British spelling\n")).toEqual({
      text: "- British spelling\n",
      truncated: false,
    });
    expect(files.read(user).text).toBe("- British spelling\n");
    expect(files.write(user, "b".repeat(1001)).text).toHaveLength(1000);
    files.write(user, "  ");
    expect(files.read(user).text).toBe("");
  });

  it("flags a file edited elsewhere that is over the limit", () => {
    const files = createInstructionsFiles();
    files.edit({ kind: "user" }, "a".repeat(1200));
    const read = files.read({ kind: "user" });
    expect(read.text).toHaveLength(1000);
    expect(read.truncated).toBe(true);
  });
});

describe("instruction layers", () => {
  it("reads yours, the group's and the app's, the app's wherever it is", () => {
    const files = createInstructionsFiles();
    files.write({ kind: "user" }, "British spelling.");
    files.write({ id: "email", kind: "group" }, "Keep it short.");
    files.write({ id: "work-messages", kind: "group" }, "No greetings.");
    files.write({ id: "com.apple.mail", kind: "app" }, "Sign off with Cheers.");
    expect(files.layers("email", "com.apple.mail")).toEqual({
      app: "Sign off with Cheers.",
      group: "Keep it short.",
      user: "British spelling.",
    });
    expect(files.layers("work-messages", "com.apple.mail")).toEqual({
      app: "Sign off with Cheers.",
      group: "No greetings.",
      user: "British spelling.",
    });
    expect(files.layers("email", null).app).toBe("");
  });

  it("lists the apps that have instructions", () => {
    const files = createInstructionsFiles();
    expect(files.appIds()).toEqual([]);
    files.write({ id: "visual studio code", kind: "app" }, "Short.");
    files.write({ id: "com.apple.mail", kind: "app" }, "Short.");
    files.edit({ id: "notes", kind: "app" }, " ");
    files.write({ id: "email", kind: "group" }, "Short.");
    expect(files.appIds()).toEqual(["com.apple.mail", "visual studio code"]);
  });

  it("removes a group's file", () => {
    const files = createInstructionsFiles();
    const group = { id: "drafts", kind: "group" } as const;
    files.write(group, "Write in full sentences.");
    files.remove(group);
    expect(files.read(group).text).toBe("");
  });
});
