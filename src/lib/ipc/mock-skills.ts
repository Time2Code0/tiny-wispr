import { choose, findName, type Span, type Unit, units } from "./mock-project";

/** Skill names the mock pretends to have read from the skill folders. */
export const MOCK_SKILL_NAMES: readonly string[] = [
  "code-review",
  "security-review",
  "tdd",
  "pr",
];

const MAX_WORDS = 4;
const MAX_COMMAND_WORDS = 3;
const SKILL_NAME = /^[\p{L}\p{N}_:-]+$/u;
const SENTENCE_END = /^[.!?]/;
const LINE_BREAK = /\n/;

const isSpace = (u: Unit | undefined) =>
  u?.kind === "space" && !LINE_BREAK.test(u.text);

function find(skills: readonly string[], phrase: string) {
  const found = findName(skills, phrase);
  const [name] = found?.names ?? [];
  return found?.names.length === 1 && name !== undefined
    ? { distance: found.distance, name }
    : null;
}

/** Mirrors `slash` in `name_skills`: "slash code review" → `/code-review`. */
function slash(all: Unit[], i: number, skills: readonly string[]): Span | null {
  const unit = all[i];
  const first = unit?.kind === "code" ? unit.text.slice(1) : "";
  if (!(unit?.text.startsWith("/") && SKILL_NAME.test(first))) {
    return null;
  }
  const ends = [i + 1];
  while (ends.length < MAX_WORDS) {
    const end = ends.at(-1) ?? i + 1;
    if (!(isSpace(all[end]) && all[end + 1]?.kind === "word")) {
      break;
    }
    ends.push(end + 2);
  }
  let best: Span | null = null;
  let phrase = first;
  ends.forEach((stop, n) => {
    if (n > 0) {
      phrase += ` ${all[stop - 1]?.text ?? ""}`;
    }
    const found = find(skills, phrase);
    if (found && (best === null || found.distance <= best.distance)) {
      best = {
        distance: found.distance,
        end: stop,
        start: i,
        text: `/${found.name}`,
        words: n + 1,
      };
    }
  });
  if (best) {
    return best;
  }
  const end = ends.at(-1) ?? i + 1;
  const after = all[end];
  const endsSentence =
    after === undefined ||
    (after.kind === "other" && SENTENCE_END.test(after.text)) ||
    (after.kind === "space" && LINE_BREAK.test(after.text));
  if (ends.length < 2 || ends.length > MAX_COMMAND_WORDS || !endsSentence) {
    return null;
  }
  const words = [first, ...ends.slice(1).map((e) => all[e - 1]?.text ?? "")];
  return {
    distance: Number.MAX_SAFE_INTEGER,
    end,
    start: i,
    text: `/${words.map((w) => w.toLowerCase()).join("-")}`,
    words: ends.length,
  };
}

const isNamePart = (u: Unit | undefined) =>
  u?.kind === "word" ||
  (u?.kind === "code" && !u.text.startsWith("/") && !u.text.startsWith("@"));

/** Mirrors `named` in `name_skills`: "the code review skill". */
function named(all: Unit[], i: number, skills: readonly string[]): Span | null {
  const unit = all[i];
  if (
    !(unit?.kind === "word" && unit.text.toLowerCase() === "skill") ||
    i < 2 ||
    !isSpace(all[i - 1]) ||
    !isNamePart(all[i - 2])
  ) {
    return null;
  }
  const starts = [i - 2];
  while (starts.length < MAX_WORDS) {
    const start = starts.at(-1) ?? i - 2;
    if (
      !(start >= 2 && isSpace(all[start - 1]) && isNamePart(all[start - 2]))
    ) {
      break;
    }
    starts.push(start - 2);
  }
  let best: Span | null = null;
  starts.forEach((start, n) => {
    const phrase = all
      .slice(start, i - 1)
      .map((u) => u.text)
      .join("");
    const found = find(skills, phrase);
    if (found && (best === null || found.distance <= best.distance)) {
      best = {
        distance: found.distance,
        end: i - 1,
        start,
        text: found.name,
        words: n + 1,
      };
    }
  });
  return best;
}

/** Mirrors `name_skills`: spoken skill names spelled as the skill is. */
export function nameSkills(text: string, skills: readonly string[]): string {
  const all = units(text);
  const spans = all.flatMap((_, at) => {
    const span = slash(all, at, skills) ?? named(all, at, skills);
    return span ? [span] : [];
  });
  const chosen = choose(spans, all.length);
  let out = "";
  let i = 0;
  while (i < all.length) {
    const span = chosen.get(i);
    out += span ? span.text : (all[i]?.text ?? "");
    i = span ? span.end : i + 1;
  }
  return out;
}
