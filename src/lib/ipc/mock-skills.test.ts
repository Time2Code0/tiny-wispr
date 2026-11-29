import { describe, expect, it } from "vitest";

import { applyPatch, defaultSettings } from "./defaults";
import { MOCK_SKILL_NAMES } from "./mock-skills";
import { approximatePolish } from "./mock-text";

const SKILLS = ["code-review", "tdd", "security-review", "pr"];

const developer = (text: string, skills: readonly string[] = SKILLS) =>
  approximatePolish(text, "light", "formal", "developer", [], skills);

describe("mock skill names", () => {
  it.each([
    ["Slash code review.", "/code-review"],
    ["slash code reviews", "/code-review"],
    ["Slash code review the auth changes.", "/code-review the auth changes"],
    ["Done. Slash security review now.", "done. /security-review now"],
    ["slash TDD", "/tdd"],
    ["Slash fix bug.", "/fix-bug"],
    ["slash help", "/help"],
    ["Slash Deploy Staging App", "/deploy-staging-app"],
    ["slash review the auth module", "/review the auth module"],
    ["Slash deploy, then wait.", "/deploy, then wait"],
    ["src slash code review", "src/code review"],
  ])("slash: %s → %s", (raw, want) => {
    expect(developer(raw)).toBe(want);
  });

  it.each([
    ["Use the code review skill.", "use the code-review skill"],
    [
      "Run the security reviews skill on this.",
      "run the security-review skill on this",
    ],
    ["Try the TDD skill", "try the tdd skill"],
    ["Use the deploy skill.", "use the deploy skill"],
    ["That takes skill.", "that takes skill"],
    ["Do a code review.", "do a code review"],
  ])("named: %s → %s", (raw, want) => {
    expect(developer(raw)).toBe(want);
  });

  it("leaves other groups alone", () => {
    expect(
      approximatePolish(
        "Use the code review skill.",
        "light",
        "formal",
        "writing",
        [],
        SKILLS
      )
    ).toBe("Use the code review skill.");
  });

  it("has sample skills for dictation", () => {
    expect(MOCK_SKILL_NAMES).toContain("code-review");
  });
});

describe("extra skill folders", () => {
  it("keeps each folder once, as Settings::apply does", () => {
    const settings = applyPatch(defaultSettings("macos"), {
      extraSkillFolders: ["/work/skills", " /work/skills ", "", "/team/skills"],
    });
    expect(settings.extraSkillFolders).toEqual([
      "/work/skills",
      "/team/skills",
    ]);
  });
});
