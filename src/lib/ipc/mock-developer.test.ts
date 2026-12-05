import { describe, expect, it } from "vitest";

import { finishDeveloper, formatDeveloper } from "./mock-developer";
import { approximatePolish } from "./mock-text";

describe("mock developer rules", () => {
  it.each([
    ["src slash lib", "src/lib"],
    ["Open src slash lib slash ipc dot ts.", "Open src/lib/ipc.ts."],
    ["c backslash users", "c\\users"],
    ["user dash id", "user-id"],
    ["user hyphen id", "user-id"],
    ["user underscore id", "user_id"],
    ["cd tilde slash dev", "cd ~/dev"],
    ["look at index dot ts", "look @index.ts"],
    ["look at the file", "look at the file"],
    ["fix issue hash 17", "fix issue #17"],
    ["echo dollar home", "echo $home"],
    ["run backtick ls backtick now", "run `ls` now"],
    ["foo equals dollar bar", "foo=$bar"],
    ["ls pipe grep", "ls|grep"],
    ["star dot ts", "*.ts"],
    ["git push dash dash force", "git push --force"],
    ["ls dash l", "ls -l"],
    ["src, slash, lib", "src/lib"],
    ["Src slash lib.", "src/lib."],
    ["camel case user id", "userId"],
    ["snake case user id", "user_id"],
    ["kebab case user id", "user-id"],
    ["pascal case user id", "UserId"],
    ["all caps user id", "USER_ID"],
    [
      "rename camel case user id to camel case account id",
      "rename userId to accountId",
    ],
    ["camel case user id dot ts", "userId.ts"],
    ["write it in all caps", "write it in all caps"],
  ])("formats %j as the app does", (input, expected) => {
    expect(formatDeveloper(input)).toBe(expected);
  });

  it.each([
    ["Fix the tests.", "fix the tests"],
    ["Fix the tests?", "fix the tests?"],
    ["I think so.", "I think so"],
    ["“Quoted” don’t.", '"quoted" don\'t'],
  ])("finishes %j as the app does", (input, expected) => {
    expect(finishDeveloper(input)).toBe(expected);
  });

  it("applies only to developer groups", () => {
    const text = "open src slash lib dot ts";
    expect(approximatePolish(text, "light", "formal", "developer")).toBe(
      "open src/lib.ts"
    );
    for (const groupType of ["messages", "email", "writing"] as const) {
      expect(approximatePolish(text, "light", "formal", groupType)).toBe(
        "Open src slash lib dot ts."
      );
    }
    expect(approximatePolish(text, "none", "formal", "developer")).toBe(text);
  });
});
