/**
 * Port of `tw-core`'s loose name matching (`text/names.rs`) and Project
 * file names (`text/project.rs`), applied to the mock Developer rules'
 * output. The mock has one made-up Project for Developer apps.
 */

export const MOCK_PROJECT_FILES: readonly string[] = [
  "README.md",
  "src/index.ts",
  "src/lib/ipc/ipcTypes.ts",
  "src/lib/listFormat.ts",
  "src/windows/main/settings-page.tsx",
  "scripts/index.ts",
];

const MIN_LEN = 3;
const MAX_WORDS = 4;
const NOT_ALPHANUMERIC = /[^\p{L}\p{N}]+/u;
const NOT_ALPHANUMERIC_ALL = /[^\p{L}\p{N}]+/gu;
const UPPER = /\p{Lu}/u;
const LOWER = /\p{Ll}/u;
const CODE = /[/\\.\-_=|*~@#$`]/;
const LEAD = /^["'([]+/;
const TRAIL = /[.,!?;:"')\]]+$/;
const WHITESPACE = /^\s+$/;
const SPACE_RUNS = /(\s+)/;
const AT_SIGN = /^@/;
const SPELLED = /[\p{Lu}_-]/u;

const key = (text: string) =>
  text.replace(NOT_ALPHANUMERIC_ALL, "").toLowerCase();

const allowed = (len: number) => {
  if (len < 5) {
    return 0;
  }
  return len < 10 ? 1 : 2;
};

const SOUNDEX: Record<string, string> = {
  b: "1",
  c: "2",
  d: "3",
  f: "1",
  g: "2",
  j: "2",
  k: "2",
  l: "4",
  m: "5",
  n: "5",
  p: "1",
  q: "2",
  r: "6",
  s: "2",
  t: "3",
  v: "1",
  x: "2",
  z: "2",
};

function soundex(word: string): string {
  const letters = [...word.toLowerCase()].filter((c) => c >= "a" && c <= "z");
  const [first, ...rest] = letters;
  if (first === undefined) {
    return word;
  }
  let out = first.toUpperCase();
  let last: string | undefined = SOUNDEX[first];
  for (const c of rest) {
    if (out.length === 4) {
      break;
    }
    const digit = SOUNDEX[c];
    if (digit !== undefined) {
      if (digit !== last) {
        out += digit;
        last = digit;
      }
    } else if (c !== "h" && c !== "w") {
      last = undefined;
    }
  }
  return out.padEnd(4, "0");
}

const phraseWords = (phrase: string) =>
  phrase
    .split(NOT_ALPHANUMERIC)
    .filter(Boolean)
    .map((w) => w.toLowerCase());

/** Split at symbols and where a lowercase letter meets a capital. */
function nameWords(name: string): string[] {
  const words: string[] = [];
  let word = "";
  let prevLower = false;
  for (const c of name) {
    const alnum = !NOT_ALPHANUMERIC.test(c);
    if ((!alnum || (prevLower && UPPER.test(c))) && word !== "") {
      words.push(word);
      word = "";
    }
    if (alnum) {
      word += c.toLowerCase();
    }
    prevLower = LOWER.test(c);
  }
  if (word !== "") {
    words.push(word);
  }
  return words;
}

function distanceWithin(a: string, b: string, limit: number): number | null {
  if (Math.abs(a.length - b.length) > limit) {
    return null;
  }
  let prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 0; i < a.length; i += 1) {
    const row = [i + 1];
    let lowest = i + 1;
    for (let j = 0; j < b.length; j += 1) {
      const cost = a[i] === b[j] ? 0 : 1;
      const value = Math.min(
        (prev[j] ?? 0) + cost,
        (prev[j + 1] ?? 0) + 1,
        (row[j] ?? 0) + 1
      );
      row.push(value);
      lowest = Math.min(lowest, value);
    }
    if (lowest > limit) {
      return null;
    }
    prev = row;
  }
  const distance = prev[b.length] ?? 0;
  return distance <= limit ? distance : null;
}

export interface Found {
  distance: number;
  names: string[];
}

/** Mirrors `Names::find`: the closest names, or null when none is close. */
export function findName(
  names: readonly string[],
  phrase: string
): Found | null {
  const k = key(phrase);
  if (k.length < MIN_LEN) {
    return null;
  }
  const sounds = phraseWords(phrase).map(soundex).join(" ");
  let best: Found | null = null;
  for (const name of new Set(names)) {
    const nameKey = key(name);
    if (nameKey.length < MIN_LEN) {
      continue;
    }
    let limit = allowed(nameKey.length);
    if (limit > 0 && nameWords(name).map(soundex).join(" ") === sounds) {
      limit += 1;
    }
    const distance = nameKey === k ? 0 : distanceWithin(k, nameKey, limit);
    if (distance === null) {
      continue;
    }
    if (best === null || distance < best.distance) {
      best = { distance, names: [name] };
    } else if (distance === best.distance) {
      best.names.push(name);
    }
  }
  return best;
}

const fileName = (path: string) => path.split("/").at(-1) ?? path;

function tail(path: string, n: number): string | null {
  const parts = path.split("/");
  return parts.length < n ? null : parts.slice(-n).join("/");
}

function extension(name: string): string | null {
  const base = fileName(name);
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot + 1).toLowerCase() : null;
}

interface FileMatch {
  distance: number;
  name: string;
  paths: string[];
}

function findFile(paths: readonly string[], phrase: string): FileMatch | null {
  const parts = phrase.split("/").length;
  const of = (p: string) => (parts === 1 ? fileName(p) : tail(p, parts));
  const candidates = paths.map(of).filter((n): n is string => n !== null);
  const found = findName(candidates, phrase);
  if (found === null) {
    return null;
  }
  const spokenExtension = extension(phrase);
  const names = found.names.filter(
    (n) => spokenExtension === null || extension(n) === spokenExtension
  );
  const [name] = names;
  if (name === undefined || names.length > 1) {
    return null;
  }
  return {
    distance: found.distance,
    name,
    paths: paths.filter((p) => of(p) === name),
  };
}

export interface Unit {
  kind: "word" | "code" | "space" | "other";
  text: string;
}

export function units(text: string): Unit[] {
  const out: Unit[] = [];
  for (const chunk of text.split(SPACE_RUNS)) {
    if (chunk === "") {
      continue;
    }
    if (WHITESPACE.test(chunk)) {
      out.push({ kind: "space", text: chunk });
      continue;
    }
    const lead = LEAD.exec(chunk)?.[0] ?? "";
    const rest = chunk.slice(lead.length);
    const trail = TRAIL.exec(rest)?.[0] ?? "";
    const core = rest.slice(0, rest.length - trail.length);
    if (lead) {
      out.push({ kind: "other", text: lead });
    }
    if (core) {
      out.push({ kind: CODE.test(core) ? "code" : "word", text: core });
    }
    if (trail) {
      out.push({ kind: "other", text: trail });
    }
  }
  return out;
}

const isPart = (u: Unit | undefined) =>
  u?.kind === "word" || u?.kind === "code";
const isAt = (u: Unit | undefined) =>
  u?.kind === "word" && u.text.toLowerCase() === "at";

export interface Span {
  distance: number;
  end: number;
  start: number;
  text: string;
  words: number;
}

function spoken(all: Unit[], start: number, end: number): string {
  return all
    .slice(start, end)
    .map((u) => u.text)
    .join("")
    .replace(AT_SIGN, "");
}

function replacement(found: FileMatch, mention: boolean): string {
  if (!mention) {
    return found.name;
  }
  const [only] = found.paths;
  return found.paths.length === 1 && only !== undefined
    ? `@${only}`
    : `@${fileName(found.name)}`;
}

/** Every file name spoken from unit `start`, one per phrase length. */
function spansAt(all: Unit[], start: number, paths: readonly string[]): Span[] {
  const spans: Span[] = [];
  const at =
    start >= 2 && all[start - 1]?.kind === "space" && isAt(all[start - 2])
      ? start - 2
      : null;
  const first = all[start];
  const mention =
    at !== null || (first?.kind === "code" && first.text.startsWith("@"));
  let end = start;
  let words = 0;
  let hasCode = false;
  while (words < MAX_WORDS && isPart(all[end])) {
    const unit = all[end];
    if (unit?.kind === "code" && end > start && unit.text.startsWith("@")) {
      break;
    }
    hasCode ||= unit?.kind === "code";
    words += 1;
    end += 1;
    const found =
      hasCode || at !== null ? findFile(paths, spoken(all, start, end)) : null;
    if (found) {
      spans.push({
        distance: found.distance,
        end,
        start: at ?? start,
        text: replacement(found, mention),
        words,
      });
    }
    if (all[end]?.kind !== "space") {
      break;
    }
    end += 1;
  }
  return spans;
}

/** The closest matches first, then the longest; no two overlap. */
export function choose(spans: Span[], length: number): Map<number, Span> {
  spans.sort(
    (a, b) => a.distance - b.distance || b.words - a.words || a.start - b.start
  );
  const taken = new Array<boolean>(length).fill(false);
  const chosen = new Map<number, Span>();
  for (const span of spans) {
    if (!taken.slice(span.start, span.end).some(Boolean)) {
      taken.fill(true, span.start, span.end);
      chosen.set(span.start, span);
    }
  }
  return chosen;
}

/** Mirrors `name_files`: spoken file names spelled as in the Project. */
export function nameProjectFiles(
  text: string,
  paths: readonly string[]
): string {
  if (paths.length === 0) {
    return text;
  }
  const all = units(text);
  const spans = all.flatMap((unit, start) =>
    isPart(unit) && !isAt(unit) ? spansAt(all, start, paths) : []
  );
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

/** Mirrors `project_vocabulary`. */
export function projectVocabulary(
  paths: readonly string[],
  max: number
): string[] {
  const named = paths
    .map((p) => ({ depth: p.split("/").length - 1, name: fileName(p) }))
    .filter(({ name }) => {
      const dot = name.lastIndexOf(".");
      const stem = dot >= 0 ? name.slice(0, dot) : name;
      return stem !== "" && SPELLED.test(stem);
    })
    .sort((a, b) => a.depth - b.depth);
  const names: string[] = [];
  for (const { name } of named) {
    if (names.length === max) {
      break;
    }
    if (!names.includes(name)) {
      names.push(name);
    }
  }
  return names;
}
