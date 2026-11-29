import { describe, expect, it } from "vitest";

import {
  findName,
  MOCK_PROJECT_FILES,
  projectVocabulary,
} from "./mock-project";
import { approximatePolish } from "./mock-text";

const FILES = [
  "src/lib/ipc/ipcTypes.ts",
  "src/main.tsx",
  "src/index.ts",
  "scripts/index.ts",
  "src-tauri/src/lib.rs",
  "README.md",
  "Dockerfile",
];

const developer = (text: string, files: readonly string[] = FILES) =>
  approximatePolish(text, "light", "formal", "developer", files);

describe("mock name matching", () => {
  const names = [
    "ipcTypes.ts",
    "code-review",
    "lib.rs",
    "README.md",
    "Dockerfile",
    "tw_core",
    "index.ts",
  ];
  it.each([
    ["ipc types.ts", ["ipcTypes.ts"]],
    ["IPC TYPES.TS", ["ipcTypes.ts"]],
    ["code review", ["code-review"]],
    ["code reviews", ["code-review"]],
    ["readme.md", ["README.md"]],
    ["lip.rs", ["lib.rs"]],
    ["docker file", ["Dockerfile"]],
    ["tw core", ["tw_core"]],
    ["code reviewers", []],
    ["index.tsx files", []],
    ["the ipc types.ts", []],
    ["lib", []],
    ["ts", []],
    ["", []],
  ])("%s", (phrase, expected) => {
    expect(findName(names, phrase)?.names ?? []).toEqual(expected);
  });

  it("allows one more letter when the words sound alike", () => {
    expect(findName(["smoke.rs"], "smoak.rs")?.names).toEqual(["smoke.rs"]);
    expect(findName(["smoke.rs"], "smile.rs")).toBeNull();
  });

  it("returns every name that ties", () => {
    expect(findName(["lid.rs", "lip.rs"], "lib.rs")?.names).toEqual([
      "lid.rs",
      "lip.rs",
    ]);
    expect(findName(["lid.rs", "lib.rs"], "lib.rs")?.names).toEqual(["lib.rs"]);
  });
});

describe("mock project file names", () => {
  it.each([
    ["Fix ipc types dot ts.", "fix ipcTypes.ts"],
    ["Open readme dot md.", "open README.md"],
    ["Open lip dot rs.", "open lib.rs"],
    ["Open lib slash ipc slash ipc types dot ts.", "open lib/ipc/ipcTypes.ts"],
    ["Open types dot ts.", "open types.ts"],
    ["Open index dot js.", "open index.js"],
    ["The docker file is old.", "the docker file is old"],
    ["Look at main dot tsx.", "look @src/main.tsx"],
    [
      "Please read at ipc types dot ts.",
      "please read @src/lib/ipc/ipcTypes.ts",
    ],
    ["Look at docker file.", "look @Dockerfile"],
    ["At index dot ts, add a test.", "@index.ts, add a test"],
    ["Look at app dot ts.", "look @app.ts"],
    ["Meet at noon.", "meet at noon"],
  ])("%s", (raw, expected) => {
    expect(developer(raw)).toBe(expected);
  });

  it("leaves other groups and a missing Project alone", () => {
    expect(
      approximatePolish(
        "Fix ipc types dot ts.",
        "light",
        "formal",
        "writing",
        FILES
      )
    ).toBe("Fix ipc types dot ts.");
    expect(developer("Fix ipc types dot ts.", [])).toBe("fix ipc types.ts");
  });

  it("teaches the models the names with their own spelling", () => {
    expect(
      projectVocabulary(
        [
          "src/lib/ipc/ipcTypes.ts",
          "README.md",
          "src/index.ts",
          "scripts/make-speech-fixture.sh",
          "docs/README.md",
          "src/main.tsx",
          "crates/tw_core/Cargo.toml",
        ],
        10
      )
    ).toEqual([
      "README.md",
      "make-speech-fixture.sh",
      "Cargo.toml",
      "ipcTypes.ts",
    ]);
    expect(projectVocabulary(MOCK_PROJECT_FILES, 1)).toHaveLength(1);
  });
});
