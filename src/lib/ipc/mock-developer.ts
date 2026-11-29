/**
 * Mirrors `tw-core`'s Developer rules (`text/developer.rs`): spoken symbols
 * and case commands become code, and the finished text has no capital at
 * the start, no final period and no curly quotes.
 */

type Join = "infix" | "prefix" | "backtick";
type Case = "camel" | "snake" | "kebab" | "pascal" | "allCaps";

const SYMBOLS: readonly [string, string, Join][] = [
  ["slash", "/", "infix"],
  ["backslash", "\\", "infix"],
  ["back slash", "\\", "infix"],
  ["dot", ".", "infix"],
  ["dash", "-", "infix"],
  ["hyphen", "-", "infix"],
  ["underscore", "_", "infix"],
  ["equals", "=", "infix"],
  ["pipe", "|", "infix"],
  ["star", "*", "infix"],
  ["tilde", "~", "prefix"],
  ["at", "@", "prefix"],
  ["hash", "#", "prefix"],
  ["dollar", "$", "prefix"],
  ["backtick", "`", "backtick"],
  ["back tick", "`", "backtick"],
];

const CASES: readonly [string, Case][] = [
  ["camel case", "camel"],
  ["snake case", "snake"],
  ["kebab case", "kebab"],
  ["pascal case", "pascal"],
  ["all caps", "allCaps"],
];

const CASE_STOP = new Set([
  "a",
  "an",
  "and",
  "are",
  "as",
  "because",
  "but",
  "for",
  "from",
  "if",
  "into",
  "is",
  "or",
  "so",
  "than",
  "that",
  "the",
  "then",
  "to",
  "was",
  "which",
  "with",
]);

const TOKEN = /(\s+)|([\p{L}\p{N}_]+(?:['’-][\p{L}\p{N}_]+)*)|(.)/gu;
const NOT_ALPHANUMERIC = /[^\p{L}\p{N}]+/u;
const SENTENCE_END = /^[.?!]$/;
const OPENING = /^["'([]$/;
const UPPER = /\p{Lu}/u;

interface Token {
  kind: "word" | "space" | "other";
  text: string;
}

type Item =
  | { kind: "word"; text: string }
  | { kind: "sym"; text: string; join: Join; spoken: string }
  | { kind: "code"; text: string }
  | { kind: "space"; text: string }
  | { kind: "other"; text: string };

const tokenize = (text: string): Token[] =>
  [...text.matchAll(TOKEN)].map(([match, space, word]) => {
    if (space !== undefined) {
      return { kind: space.includes("\n") ? "other" : "space", text: match };
    }
    return { kind: word === undefined ? "other" : "word", text: match };
  });

/** The longest phrase of `table` spoken at token `i`, and its token count. */
function spokenAt<E extends readonly [string, ...unknown[]]>(
  tokens: Token[],
  i: number,
  table: readonly E[]
): [E, number] | undefined {
  let best: [E, number] | undefined;
  for (const entry of table) {
    const words = entry[0].split(" ");
    const n = words.length * 2 - 1;
    const matched = words.every(
      (word, k) =>
        tokens[i + k * 2]?.kind === "word" &&
        tokens[i + k * 2]?.text.toLowerCase() === word &&
        (k === 0 || tokens[i + k * 2 - 1]?.kind === "space")
    );
    if (matched && (best === undefined || n > best[1])) {
      best = [entry, n];
    }
  }
  return best;
}

const capital = (part: string) => part.charAt(0).toUpperCase() + part.slice(1);

function identifier(kind: Case, words: string[]): string {
  const parts = words
    .flatMap((word) => word.split(NOT_ALPHANUMERIC))
    .filter(Boolean)
    .map((part) => part.toLowerCase());
  switch (kind) {
    case "camel":
      return parts.map((p, n) => (n === 0 ? p : capital(p))).join("");
    case "pascal":
      return parts.map(capital).join("");
    case "snake":
      return parts.join("_");
    case "kebab":
      return parts.join("-");
    default:
      return parts.join("_").toUpperCase();
  }
}

/** The words after a case command, and the index after them. */
function caseWords(tokens: Token[], start: number): [string[], number] {
  const words: string[] = [];
  let j = start;
  while (
    tokens[j]?.kind === "space" &&
    tokens[j + 1]?.kind === "word" &&
    !CASE_STOP.has(tokens[j + 1]?.text.toLowerCase() ?? "") &&
    spokenAt(tokens, j + 1, SYMBOLS) === undefined &&
    spokenAt(tokens, j + 1, CASES) === undefined
  ) {
    words.push(tokens[j + 1]?.text ?? "");
    j += 2;
  }
  return [words, j];
}

function lex(text: string): Item[] {
  const tokens = tokenize(text);
  const items: Item[] = [];
  let i = 0;
  while (i < tokens.length) {
    const command = spokenAt(tokens, i, CASES);
    if (command) {
      const [words, end] = caseWords(tokens, i + command[1]);
      if (words.length > 0) {
        items.push({ kind: "code", text: identifier(command[0][1], words) });
        i = end;
        continue;
      }
    }
    const symbol = spokenAt(tokens, i, SYMBOLS);
    if (symbol) {
      const [[, mark, join], n] = symbol;
      const spoken = tokens
        .slice(i, i + n)
        .map((t) => t.text)
        .join("");
      items.push({ join, kind: "sym", spoken, text: mark });
      i += n;
      continue;
    }
    const token = tokens[i] as Token;
    items.push({ kind: token.kind, text: token.text });
    i += 1;
  }
  return items;
}

const joinable = (item: Item | undefined) =>
  item?.kind === "word" || item?.kind === "sym" || item?.kind === "code";

function before(items: Item[], i: number): Item | undefined {
  const prev = items[i - 1];
  return prev?.kind === "space" ? items[i - 2] : prev;
}

function after(items: Item[], i: number): [number, Item | undefined] {
  const next = items[i + 1]?.kind === "space" ? i + 2 : i + 1;
  return [next, items[next]];
}

const startsSentence = (prev: Item | undefined) =>
  prev === undefined ||
  (prev.kind === "other" &&
    (prev.text.includes("\n") || SENTENCE_END.test(prev.text)));

const isSym = (item: Item | undefined, text: string) =>
  item?.kind === "sym" && item.text === text;

/** "at" becomes `@` only at a sentence start or before code. */
function keepEverydayAt(items: Item[]): void {
  items.forEach((item, i) => {
    if (item.kind !== "sym" || item.text !== "@") {
      return;
    }
    if (startsSentence(before(items, i))) {
      return;
    }
    const [j, next] = after(items, i);
    const [, following] = after(items, j);
    const codeFollows =
      next?.kind === "sym" ||
      (joinable(next) &&
        following?.kind === "sym" &&
        following.join === "infix");
    if (!codeFollows) {
      items[i] = { kind: "word", text: item.spoken };
    }
  });
}

function dropCommasAtSymbols(items: Item[]): Item[] {
  const keep = items.map(
    (item, i) =>
      !(
        item.kind === "other" &&
        item.text === "," &&
        (before(items, i)?.kind === "sym" || after(items, i)[1]?.kind === "sym")
      )
  );
  const out: Item[] = [];
  items.forEach((item, i) => {
    if (keep[i] && !(item.kind === "space" && out.at(-1)?.kind === "space")) {
      out.push(item);
    }
  });
  return out;
}

function dashJoinsLeft(items: Item[], i: number): boolean {
  const [, next] = after(items, i);
  const run = isSym(next, "-");
  const letter = next?.kind === "word" && [...next.text].length === 1;
  return joinable(before(items, i)) && !run && !letter;
}

/** Whether each symbol attaches to the item before and after it. */
function joins(items: Item[]): [boolean, boolean][] {
  let openBacktick = false;
  return items.map((item, i): [boolean, boolean] => {
    if (item.kind !== "sym") {
      return [false, false];
    }
    if (item.join === "prefix") {
      return [false, true];
    }
    if (item.join === "backtick") {
      openBacktick = !openBacktick;
      return openBacktick ? [false, true] : [true, false];
    }
    if (item.text === "-" && !isSym(before(items, i), "-")) {
      return [dashJoinsLeft(items, i), true];
    }
    return [joinable(before(items, i)), true];
  });
}

function decapitalize(word: string): string {
  const first = word.charAt(0);
  const rest = word.slice(1);
  const isI = first === "I" && (rest === "" || rest.startsWith("'"));
  if (!UPPER.test(first) || isI || UPPER.test(rest)) {
    return word;
  }
  return first.toLowerCase() + rest;
}

function gluedSpaces(items: Item[]): boolean[] {
  const attach = joins(items);
  return items.map((item, i) => {
    if (item.kind !== "space") {
      return false;
    }
    const left = items[i - 1];
    const right = items[i + 1];
    return (
      (left?.kind === "sym" &&
        (attach[i - 1]?.[1] ?? false) &&
        joinable(right)) ||
      (right?.kind === "sym" && (attach[i + 1]?.[0] ?? false) && joinable(left))
    );
  });
}

function runEnd(items: Item[], glued: boolean[], start: number): number {
  let end = start + 1;
  for (;;) {
    if (joinable(items[end])) {
      end += 1;
    } else if (glued[end]) {
      end += 2;
    } else {
      return end;
    }
  }
}

function render(run: Item[], atStart: boolean): string {
  return run
    .filter((item) => item.kind !== "space")
    .map((item, n) =>
      item.kind === "word" && n === 0 && atStart
        ? decapitalize(item.text)
        : item.text
    )
    .join("");
}

/** Spoken symbols and case commands as code: "src slash lib" → `src/lib`. */
export function formatDeveloper(text: string): string {
  const lexed = lex(text);
  keepEverydayAt(lexed);
  const items = dropCommasAtSymbols(lexed);
  const glued = gluedSpaces(items);
  let out = "";
  let i = 0;
  while (i < items.length) {
    const item = items[i] as Item;
    if (!joinable(item)) {
      out += item.text;
      i += 1;
      continue;
    }
    const end = runEnd(items, glued, i);
    const run = items.slice(i, end);
    const code = run.some((r) => r.kind !== "word" && r.kind !== "space");
    out += code
      ? render(run, startsSentence(before(items, i)))
      : run.map((r) => r.text).join("");
    i = end;
  }
  return out;
}

/** No capital at the start, no final period, straight quotes. */
export function finishDeveloper(text: string): string {
  const straight = text
    .replaceAll("‘", "'")
    .replaceAll("’", "'")
    .replaceAll("“", '"')
    .replaceAll("”", '"');
  const tokens = tokenize(straight);
  const first = tokens.findIndex(
    (t) => t.kind === "word" || (t.kind === "other" && !OPENING.test(t.text))
  );
  const token = tokens[first];
  if (token?.kind === "word") {
    token.text = decapitalize(token.text);
  }
  const out = tokens.map((t) => t.text).join("");
  const body = out.trimEnd();
  if (body.endsWith(".") && !body.endsWith("..")) {
    return body.slice(0, -1) + out.slice(body.length);
  }
  return out;
}
