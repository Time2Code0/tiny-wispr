import type { CleanupLevel, GroupType, WritingStyle } from "./types";

import { finishDeveloper, formatDeveloper } from "./mock-developer";
import { nameProjectFiles } from "./mock-project";
import { nameSkills } from "./mock-skills";

const WHITESPACE = /\s+/g;
const TERMINAL = /[.!?…]$/;
const FINAL_PERIOD = /\.$/;

/**
 * How long the language model may take on `words` words: 20 seconds, plus
 * 10 seconds for every 100 words beyond the first 100. Mirrors
 * `model_time_limit_ms` in `tw-core`.
 */
export function modelTimeLimitMs(words: number): number {
  return 20_000 + Math.max(0, words - 100) * 100;
}

/**
 * A rough stand-in for the rule-based pipeline behind `test_polish`: it
 * capitalises and sets the final punctuation by style, so the Style page's
 * example changes in the browser, and applies the Developer rules and
 * the Project's file names and skill names in Developer groups. The app does much more.
 */
export function approximatePolish(
  text: string,
  level: CleanupLevel,
  style: WritingStyle,
  groupType: GroupType,
  projectFiles: readonly string[] = [],
  skillNames: readonly string[] = []
): string {
  if (groupType !== "developer" || level === "none") {
    return styled(text, level, style, groupType);
  }
  const coded = nameSkills(
    nameProjectFiles(
      formatDeveloper(text.replace(WHITESPACE, " ").trim()),
      projectFiles
    ),
    skillNames
  );
  return finishDeveloper(styled(coded, level, style, groupType));
}

function styled(
  text: string,
  level: CleanupLevel,
  style: WritingStyle,
  groupType: GroupType
): string {
  const body = text.replace(WHITESPACE, " ").trim();
  if (level === "none" || body === "") {
    return text;
  }
  const capitalised = body.charAt(0).toUpperCase() + body.slice(1);
  const terminated = TERMINAL.test(capitalised)
    ? capitalised
    : `${capitalised}.`;
  switch (style) {
    case "casual":
      return groupType === "messages"
        ? terminated.replace(FINAL_PERIOD, "")
        : terminated;
    case "veryCasual":
      return (terminated.charAt(0).toLowerCase() + terminated.slice(1)).replace(
        FINAL_PERIOD,
        ""
      );
    case "excited":
      return terminated.replace(FINAL_PERIOD, "!");
    default:
      return terminated;
  }
}
