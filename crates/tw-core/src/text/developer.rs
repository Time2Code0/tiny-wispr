//! Developer rules: spoken symbols and case commands become code, and the
//! finished text has no capital at the start, no final period and no curly
//! quotes. Only for the Developer Group type.

use std::borrow::Cow;

use super::DictionaryEntry;
use super::dictionary::proper_nouns;
use super::snippets::code_placeholder;
use super::words::{Kind, SENTENCE_END, Token, decapitalize, tokenize};

/// The text with every piece of code it made, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Coded {
    pub pieces: Vec<Piece>,
    /// Symbols and case commands turned into code.
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(String),
    /// Made by the rules; later steps and the model must leave it alone.
    Code(String),
}

/// How a symbol attaches to its neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Join {
    /// To the words on both sides: `src/lib`.
    Infix,
    /// To the word after it only: `cd ~/dev`, `#17`.
    Prefix,
    /// Opening attaches to the word after it, closing to the word before.
    Backtick,
}

const SYMBOLS: &[(&str, &str, Join)] = &[
    ("slash", "/", Join::Infix),
    ("backslash", "\\", Join::Infix),
    ("back slash", "\\", Join::Infix),
    ("dot", ".", Join::Infix),
    ("dash", "-", Join::Infix),
    ("hyphen", "-", Join::Infix),
    ("underscore", "_", Join::Infix),
    ("equals", "=", Join::Infix),
    ("pipe", "|", Join::Infix),
    ("star", "*", Join::Infix),
    ("tilde", "~", Join::Prefix),
    ("at", "@", Join::Prefix),
    ("hash", "#", Join::Prefix),
    ("dollar", "$", Join::Prefix),
    ("backtick", "`", Join::Backtick),
    ("back tick", "`", Join::Backtick),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    Camel,
    Snake,
    Kebab,
    Pascal,
    AllCaps,
}

const CASES: &[(&str, Case)] = &[
    ("camel case", Case::Camel),
    ("snake case", Case::Snake),
    ("kebab case", Case::Kebab),
    ("pascal case", Case::Pascal),
    ("all caps", Case::AllCaps),
];

/// Words that end the identifier after a case command, so "camel case user
/// id to camel case account id" makes two identifiers.
const CASE_STOP: &[&str] = &[
    "a", "an", "and", "are", "as", "because", "but", "for", "from", "if", "into", "is", "or", "so",
    "than", "that", "the", "then", "to", "was", "which", "with",
];

#[derive(Debug, Clone)]
enum Item<'a> {
    Word(Cow<'a, str>),
    Sym {
        symbol: &'static str,
        join: Join,
        spoken: String,
    },
    /// An identifier from a case command.
    Code(String),
    /// Spaces or tabs without a line break.
    Space(Cow<'a, str>),
    /// Punctuation or a line break.
    Other(Token<'a>),
}

impl Item<'_> {
    fn joinable(&self) -> bool {
        matches!(self, Item::Word(_) | Item::Sym { .. } | Item::Code(_))
    }

    fn is_space(&self) -> bool {
        matches!(self, Item::Space(_))
    }

    fn text(&self) -> &str {
        match self {
            Item::Word(t) | Item::Space(t) => t,
            Item::Sym { symbol, .. } => symbol,
            Item::Code(t) => t,
            Item::Other(t) => &t.text,
        }
    }
}

/// The longest entry of `table` spoken at token `i`, and how many tokens it
/// takes.
fn spoken_at<T: Copy>(tokens: &[Token<'_>], i: usize, table: &[(&str, T)]) -> Option<(T, usize)> {
    let mut best: Option<(T, usize)> = None;
    for &(phrase, value) in table {
        let mut n = 0;
        let mut matched = true;
        for (k, word) in phrase.split(' ').enumerate() {
            if k > 0 {
                if !tokens.get(i + n).is_some_and(Token::is_inline_space) {
                    matched = false;
                    break;
                }
                n += 1;
            }
            match tokens.get(i + n) {
                Some(t) if t.is_word() && t.lower() == word => n += 1,
                _ => {
                    matched = false;
                    break;
                }
            }
        }
        if matched && best.is_none_or(|(_, len)| n > len) {
            best = Some((value, n));
        }
    }
    best
}

fn symbol_at(tokens: &[Token<'_>], i: usize) -> Option<((&'static str, Join), usize)> {
    let table: Vec<(&str, (&'static str, Join))> = SYMBOLS
        .iter()
        .map(|&(spoken, symbol, join)| (spoken, (symbol, join)))
        .collect();
    spoken_at(tokens, i, &table)
}

fn identifier(case: Case, words: &[&str]) -> String {
    let parts: Vec<String> = words
        .iter()
        .flat_map(|w| w.split(|c: char| !c.is_alphanumeric()))
        .filter(|p| !p.is_empty())
        .map(str::to_lowercase)
        .collect();
    let capital = |p: &String| -> String {
        let mut chars = p.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    };
    match case {
        Case::Camel => parts
            .iter()
            .enumerate()
            .map(|(n, p)| if n == 0 { p.clone() } else { capital(p) })
            .collect(),
        Case::Pascal => parts.iter().map(capital).collect(),
        Case::Snake => parts.join("_"),
        Case::Kebab => parts.join("-"),
        Case::AllCaps => parts.join("_").to_uppercase(),
    }
}

/// Symbol words and case commands found; everything else as it was.
fn lex(text: &str) -> Vec<Item<'_>> {
    let tokens = tokenize(text);
    let mut items = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if let Some((case, n)) = spoken_at(&tokens, i, CASES) {
            let mut words = Vec::new();
            let mut j = i + n;
            while tokens.get(j).is_some_and(Token::is_inline_space)
                && let Some(word) = tokens.get(j + 1)
                && word.is_word()
                && !CASE_STOP.contains(&word.lower().as_str())
                && symbol_at(&tokens, j + 1).is_none()
                && spoken_at(&tokens, j + 1, CASES).is_none()
            {
                words.push(word.text.as_ref());
                j += 2;
            }
            if !words.is_empty() {
                items.push(Item::Code(identifier(case, &words)));
                i = j;
                continue;
            }
        }
        if let Some(((symbol, join), n)) = symbol_at(&tokens, i) {
            let spoken = tokens[i..i + n].iter().map(|t| t.text.as_ref()).collect();
            items.push(Item::Sym {
                symbol,
                join,
                spoken,
            });
            i += n;
            continue;
        }
        let token = tokens[i].clone();
        items.push(match token.kind {
            Kind::Word => Item::Word(token.text),
            Kind::Space if token.is_inline_space() => Item::Space(token.text),
            _ => Item::Other(token),
        });
        i += 1;
    }
    items
}

/// The item before `i`, past one space.
fn before<'i, 'a>(items: &'i [Item<'a>], i: usize) -> Option<&'i Item<'a>> {
    let prev = items.get(i.checked_sub(1)?)?;
    if prev.is_space() {
        items.get(i.checked_sub(2)?)
    } else {
        Some(prev)
    }
}

/// The item after `i`, past one space, and its index.
fn after<'i, 'a>(items: &'i [Item<'a>], i: usize) -> Option<(usize, &'i Item<'a>)> {
    let next = i + 1;
    let next = if items.get(next).is_some_and(Item::is_space) {
        next + 1
    } else {
        next
    };
    items.get(next).map(|item| (next, item))
}

fn starts_sentence(prev: Option<&Item<'_>>) -> bool {
    match prev {
        None => true,
        Some(Item::Other(token)) => token.is_newline() || token.is_punct(SENTENCE_END),
        Some(_) => false,
    }
}

fn is_sym(item: Option<&Item<'_>>, symbol: &str) -> bool {
    matches!(item, Some(Item::Sym { symbol: s, .. }) if *s == symbol)
}

/// "at" is also an everyday word: it becomes `@` only at the start of a
/// sentence or before code ("at index dot ts").
fn keep_everyday_at(items: &mut [Item<'_>]) {
    for i in 0..items.len() {
        if !is_sym(items.get(i), "@") || starts_sentence(before(items, i)) {
            continue;
        }
        let code_follows = match after(items, i) {
            Some((_, Item::Sym { .. })) => true,
            Some((j, item)) if item.joinable() => matches!(
                after(items, j),
                Some((
                    _,
                    Item::Sym {
                        join: Join::Infix,
                        ..
                    }
                ))
            ),
            _ => false,
        };
        if !code_follows && let Item::Sym { spoken, .. } = &items[i] {
            items[i] = Item::Word(Cow::Owned(spoken.clone()));
        }
    }
}

/// Whisper often puts commas around spoken symbols ("src, slash, lib").
fn drop_commas_at_symbols(items: Vec<Item<'_>>) -> Vec<Item<'_>> {
    let comma = |item: &Item<'_>| matches!(item, Item::Other(t) if t.is_punct(&[',']));
    let keep: Vec<bool> = (0..items.len())
        .map(|i| {
            !comma(&items[i])
                || !(matches!(before(&items, i), Some(Item::Sym { .. }))
                    || matches!(after(&items, i), Some((_, Item::Sym { .. }))))
        })
        .collect();
    let mut out: Vec<Item<'_>> = Vec::with_capacity(items.len());
    for (item, keep) in items.into_iter().zip(keep) {
        if !keep || (item.is_space() && out.last().is_some_and(Item::is_space)) {
            continue;
        }
        out.push(item);
    }
    out
}

/// Whether each symbol attaches to the item before and after it.
fn joins(items: &[Item<'_>]) -> Vec<(bool, bool)> {
    let mut open_backtick = false;
    (0..items.len())
        .map(|i| {
            let Item::Sym { symbol, join, .. } = &items[i] else {
                return (false, false);
            };
            let prev = before(items, i);
            let joinable_before = prev.is_some_and(Item::joinable);
            match join {
                Join::Infix if *symbol == "-" && !is_sym(prev, "-") => {
                    // "dash dash force" and "dash l" are flags: `--force`, `-l`.
                    let next = after(items, i);
                    let run = next.is_some_and(|(_, item)| is_sym(Some(item), "-"));
                    let letter = next.is_some_and(
                        |(_, item)| matches!(item, Item::Word(w) if w.chars().count() == 1),
                    );
                    (joinable_before && !run && !letter, true)
                }
                Join::Infix => (joinable_before, true),
                Join::Prefix => (false, true),
                Join::Backtick => {
                    open_backtick = !open_backtick;
                    if open_backtick {
                        (false, true)
                    } else {
                        (true, false)
                    }
                }
            }
        })
        .collect()
}

/// Spoken symbols and case commands as code, apart from the rest of the
/// text. Code at the start of a sentence starts in lowercase unless it starts
/// with one of the `proper` nouns.
pub(crate) fn code(text: &str, proper: &[String]) -> Coded {
    let mut items = lex(text);
    keep_everyday_at(&mut items);
    let items = drop_commas_at_symbols(items);
    let joins = joins(&items);
    let count = items
        .iter()
        .filter(|item| matches!(item, Item::Sym { .. } | Item::Code(_)))
        .count();
    // A space goes when the symbol on either side attaches across it.
    let glued: Vec<bool> = (0..items.len())
        .map(|i| {
            if !items[i].is_space() || i == 0 || i + 1 >= items.len() {
                return false;
            }
            let (left, right) = (&items[i - 1], &items[i + 1]);
            (matches!(left, Item::Sym { .. }) && joins[i - 1].1 && right.joinable())
                || (matches!(right, Item::Sym { .. }) && joins[i + 1].0 && left.joinable())
        })
        .collect();

    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < items.len() {
        if !items[i].joinable() {
            text.push_str(items[i].text());
            i += 1;
            continue;
        }
        // A run of words, symbols and identifiers with no space left inside.
        let start = i;
        let mut end = i + 1;
        loop {
            if items.get(end).is_some_and(Item::joinable) {
                end += 1;
            } else if glued.get(end) == Some(&true) {
                end += 2;
            } else {
                break;
            }
        }
        let run = &items[start..end];
        if run.iter().all(|item| matches!(item, Item::Word(_))) {
            run.iter().for_each(|item| text.push_str(item.text()));
            i = end;
            continue;
        }
        let at_start = starts_sentence(before(&items, start));
        let mut code = String::new();
        for (n, item) in run.iter().enumerate() {
            if !item.is_space() {
                match item {
                    Item::Word(word) if n == 0 && at_start && !proper.iter().any(|p| p == word) => {
                        code.push_str(&decapitalize(word));
                    }
                    _ => code.push_str(item.text()),
                }
            }
        }
        if !text.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut text)));
        }
        pieces.push(Piece::Code(code));
        i = end;
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    Coded {
        pieces,
        count: u32::try_from(count).unwrap_or(u32::MAX),
    }
}

impl Coded {
    /// The text with each piece of code as a placeholder character, and the
    /// code in order. Code past the placeholder limit stays as text.
    pub(crate) fn mark(self) -> (String, Vec<String>) {
        let mut text = String::new();
        let mut code = Vec::new();
        for piece in self.pieces {
            match piece {
                Piece::Text(t) => text.push_str(&t),
                Piece::Code(c) => match code_placeholder(code.len()) {
                    Some(placeholder) => {
                        text.push(placeholder);
                        code.push(c);
                    }
                    None => text.push_str(&c),
                },
            }
        }
        (text, code)
    }
}

/// Spoken symbols and case commands as code: "src slash lib" → `src/lib`.
pub fn format_developer(text: &str) -> String {
    code(text, &[])
        .pieces
        .into_iter()
        .map(|p| match p {
            Piece::Text(t) | Piece::Code(t) => t,
        })
        .collect()
}

/// No capital at the start (names in the dictionary keep theirs), no final
/// period, straight quotes.
pub fn finish_developer(text: &str, dictionary: &[DictionaryEntry]) -> String {
    let text: String = text
        .chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            c => c,
        })
        .collect();
    let mut tokens = tokenize(&text);
    let proper = proper_nouns(dictionary);
    if let Some(i) = tokens
        .iter()
        .position(|t| !t.is_space() && !t.is_punct(&['"', '\'', '(', '[']))
        && tokens[i].is_word()
        && !proper.iter().any(|p| tokens[i].text == p.as_str())
    {
        let lowered = decapitalize(&tokens[i].text).into_owned();
        tokens[i] = Token::new(Kind::Word, lowered);
    }
    let mut out: String = tokens.iter().map(|t| t.text.as_ref()).collect();
    let body = out.trim_end();
    if body.ends_with('.') && !body.ends_with("..") {
        out.replace_range(body.len() - 1..body.len(), "");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::dictionary::tests::entry;
    use super::*;

    #[test]
    fn symbols_join_the_words_around_them() {
        let cases = [
            ("src slash lib", "src/lib"),
            (
                "Open src slash lib slash ipc dot ts.",
                "Open src/lib/ipc.ts.",
            ),
            ("c backslash users", "c\\users"),
            ("c back slash users", "c\\users"),
            ("index dot ts", "index.ts"),
            ("user dash id", "user-id"),
            ("user hyphen id", "user-id"),
            ("user underscore id", "user_id"),
            ("cd tilde slash dev", "cd ~/dev"),
            ("ping at claude", "ping at claude"),
            ("at index dot ts", "@index.ts"),
            ("look at index dot ts", "look @index.ts"),
            ("look at the file", "look at the file"),
            ("fix issue hash 17", "fix issue #17"),
            ("echo dollar home", "echo $home"),
            ("run backtick ls backtick now", "run `ls` now"),
            ("run back tick ls back tick", "run `ls`"),
            ("foo equals bar", "foo=bar"),
            ("ls pipe grep", "ls|grep"),
            ("star dot ts", "*.ts"),
            ("a star b", "a*b"),
            ("slash help", "/help"),
            ("dot env", ".env"),
            ("git push dash dash force", "git push --force"),
            ("ls dash l", "ls -l"),
            ("version 2 dot 0", "version 2.0"),
            ("src, slash, lib", "src/lib"),
            ("Src slash lib.", "src/lib."),
            ("Fix it. Src slash lib", "Fix it. src/lib"),
            ("README dot md", "README.md"),
            ("foo equals dollar bar", "foo=$bar"),
            ("dot dot slash lib", "../lib"),
        ];
        for (input, want) in cases {
            assert_eq!(format_developer(input), want, "{input:?}");
        }
    }

    #[test]
    fn case_commands_make_identifiers() {
        let cases = [
            ("camel case user id", "userId"),
            ("snake case user id", "user_id"),
            ("kebab case user id", "user-id"),
            ("pascal case user id", "UserId"),
            ("all caps user id", "USER_ID"),
            ("Camel case User ID.", "userId."),
            (
                "rename camel case user id to camel case account id",
                "rename userId to accountId",
            ),
            ("snake case get user by id", "get_user_by_id"),
            ("camel case user id dot ts", "userId.ts"),
            ("all caps api key equals 1", "API_KEY=1"),
            ("kebab case sign-in page", "sign-in-page"),
            ("pascal case user, then save", "User, then save"),
            ("write it in all caps", "write it in all caps"),
            ("camel case is fine", "camel case is fine"),
        ];
        for (input, want) in cases {
            assert_eq!(format_developer(input), want, "{input:?}");
        }
    }

    #[test]
    fn code_is_kept_apart_and_counted() {
        let coded = code("open src slash lib and camel case user id", &[]);
        assert_eq!(
            coded.pieces,
            [
                Piece::Text("open ".into()),
                Piece::Code("src/lib".into()),
                Piece::Text(" and ".into()),
                Piece::Code("userId".into()),
            ]
        );
        assert_eq!(coded.count, 2);
        assert_eq!(code("just words", &[]).count, 0);
    }

    #[test]
    fn finished_text_starts_lowercase_without_a_final_period() {
        let dictionary = [entry("Kubernetes", None, 1)];
        let cases = [
            ("Fix the tests.", "fix the tests"),
            ("Fix the tests?", "fix the tests?"),
            ("Wait...", "wait..."),
            ("I think so.", "I think so"),
            ("NASA rules.", "NASA rules"),
            ("Kubernetes is down.", "Kubernetes is down"),
            (
                "“Quoted” and ‘single’ don’t.",
                "\"quoted\" and 'single' don't",
            ),
            ("Line one.\nLine two.", "line one.\nLine two"),
            ("UserId is wrong.", "UserId is wrong"),
            ("", ""),
        ];
        for (input, want) in cases {
            assert_eq!(finish_developer(input, &dictionary), want, "{input:?}");
        }
    }
}
