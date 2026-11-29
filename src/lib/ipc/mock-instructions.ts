import type { InstructionsScope, InstructionsText } from "./types";

import { MAX_INSTRUCTIONS_CHARS } from "./types";

const KEPT = /[A-Za-z0-9_-]/;

/** Cuts `text` at the limit in characters, as `instructions::limit` does. */
export function limitInstructions(text: string): InstructionsText {
  const chars = Array.from(text);
  return chars.length > MAX_INSTRUCTIONS_CHARS
    ? { text: chars.slice(0, MAX_INSTRUCTIONS_CHARS).join(""), truncated: true }
    : { text, truncated: false };
}

/** Mirrors the byte encoding of ids in `InstructionsScope::file_name`. */
function encode(id: string): string {
  let out = "";
  for (const [i, byte] of new TextEncoder().encode(id).entries()) {
    const char = String.fromCharCode(byte);
    out +=
      byte < 128 && (KEPT.test(char) || (char === "." && i > 0))
        ? char
        : `%${byte.toString(16).toUpperCase().padStart(2, "0")}`;
  }
  return out;
}

/** The file's path in the data folder's `instructions` folder. */
export function instructionsFileName(scope: InstructionsScope): string {
  switch (scope.kind) {
    case "user":
      return "user.md";
    case "group":
      return `groups/${encode(scope.id)}.md`;
    default:
      return `apps/${encode(scope.id)}.md`;
  }
}

/** The `instructions` folder, in memory. */
export function createInstructionsFiles() {
  const files = new Map<string, string>();
  return {
    /** Changes a file as another editor would, without the limit. */
    edit(scope: InstructionsScope, text: string) {
      files.set(instructionsFileName(scope), text);
    },
    read(scope: InstructionsScope): InstructionsText {
      return limitInstructions(files.get(instructionsFileName(scope)) ?? "");
    },
    write(scope: InstructionsScope, text: string): InstructionsText {
      const limited = limitInstructions(text);
      if (limited.text.trim() === "") {
        files.delete(instructionsFileName(scope));
        return { text: "", truncated: false };
      }
      files.set(instructionsFileName(scope), limited.text);
      return limited;
    },
  };
}
