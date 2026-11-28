//! Writing styles: capitals and final punctuation per Group type.

use super::dictionary::proper_nouns;
use super::snippets::is_placeholder;
use super::words::{Kind, SENTENCE_END, Token, decapitalize, join, tokenize};
use super::{DictionaryEntry, WritingStyle};
use crate::groups::GroupType;

/// Casual styles drop the final period only in short messages.
const MAX_CASUAL_SENTENCES: usize = 10;
/// A final period after these belongs to the word.
const ABBREVIATIONS: &[&str] = &[
    "etc", "inc", "ltd", "corp", "jr", "sr", "dr", "mr", "mrs", "ms", "vs", "approx",
];

pub fn apply_style(text: &str, style: WritingStyle, group_type: GroupType) -> String {
    apply_style_with(text, style, group_type, &[])
}

/// [`apply_style`] that also keeps the capitals of dictionary words in very
/// casual.
pub fn apply_style_with(
    text: &str,
    style: WritingStyle,
    group_type: GroupType,
    dictionary: &[DictionaryEntry],
) -> String {
    let body = text.trim_end();
    let tail = &text[body.len()..];
    if body.is_empty() {
        return text.to_owned();
    }
    let body = match style {
        WritingStyle::Formal => ensure_terminal(body),
        WritingStyle::Casual => {
            if group_type == GroupType::Messages && sentence_count(body) <= MAX_CASUAL_SENTENCES {
                drop_final_period(body).to_owned()
            } else {
                body.to_owned()
            }
        }
        WritingStyle::VeryCasual => {
            let lowered = lowercase_sentence_starts(body, &proper_nouns(dictionary));
            drop_final_period(&lowered).to_owned()
        }
        WritingStyle::Excited => {
            let body = ensure_terminal(body);
            match removable_final_period(&body) {
                // A snippet's expansion is kept exactly, nothing glued to it.
                Some(stem) if !stem.ends_with(is_placeholder) => format!("{stem}!"),
                _ => body,
            }
        }
    };
    body + tail
}

/// URLs, emails, paths and code keep their punctuation and case.
fn is_codeish(word: &str) -> bool {
    word.contains("://")
        || word.chars().any(|c| {
            matches!(
                c,
                '/' | '\\' | '@' | '_' | '{' | '}' | '<' | '>' | '=' | '`' | '|' | '~' | '#'
            )
        })
}

fn last_word(body: &str) -> &str {
    body.rsplit(char::is_whitespace).next().unwrap_or(body)
}

/// The text without its final period, if the period ends a sentence rather
/// than an abbreviation ("p.m.", "etc."), a URL or an ellipsis.
fn removable_final_period(body: &str) -> Option<&str> {
    let stem = body.strip_suffix('.')?;
    let word = last_word(stem);
    let bare = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    let ends_in_letter = stem
        .chars()
        .last()
        .is_some_and(|c| c.is_alphanumeric() || is_placeholder(c))
        || stem.ends_with(['"', '\u{201D}', ')', '\'']);
    let abbreviation = bare.contains('.') || ABBREVIATIONS.contains(&bare.to_lowercase().as_str());
    (ends_in_letter && !abbreviation && !is_codeish(word)).then_some(stem)
}

fn drop_final_period(body: &str) -> &str {
    removable_final_period(body).unwrap_or(body)
}

/// Adds a period to a final sentence that has none, when it looks like a
/// full sentence: capitalised, at least three words, plain prose.
fn ensure_terminal(body: &str) -> String {
    let line = body.rsplit('\n').next().unwrap_or(body);
    let sentence = line
        .rsplit_once(['.', '?', '!'])
        .map_or(line, |(_, rest)| rest)
        .trim();
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let looks_like_sentence = words.len() >= 3
        && sentence.chars().next().is_some_and(char::is_uppercase)
        && body.chars().last().is_some_and(char::is_alphanumeric)
        && !words.iter().any(|w| is_codeish(w));
    if looks_like_sentence {
        format!("{body}.")
    } else {
        body.to_owned()
    }
}

fn sentence_count(body: &str) -> usize {
    let tokens = tokenize(body);
    let ends = tokens
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            t.is_punct(SENTENCE_END)
                && i.checked_sub(1).is_some_and(|p| tokens[p].is_word())
                && tokens.get(i + 1).is_none_or(Token::is_space)
        })
        .count();
    let open_end = !body.ends_with(SENTENCE_END);
    (ends + usize::from(open_end)).max(1)
}

/// "Hey. How are you?" → "hey. how are you?" Keeps "I", acronyms, inner
/// capitals, dictionary proper nouns and anything that looks like a URL.
fn lowercase_sentence_starts(body: &str, proper: &[String]) -> String {
    let mut tokens = tokenize(body);
    let mut at_start = true;
    for i in 0..tokens.len() {
        let token = &tokens[i];
        match token.kind {
            Kind::Word if at_start => {
                at_start = false;
                let glued = tokens
                    .get(i + 1)
                    .is_some_and(|t| t.is_punct(&['.', '/', '@', ':', '_']))
                    && tokens.get(i + 2).is_some_and(Token::is_word);
                if glued || proper.iter().any(|p| token.text == p.as_str()) {
                    continue;
                }
                let lowered = decapitalize(&token.text).into_owned();
                tokens[i] = Token::new(Kind::Word, lowered);
            }
            Kind::Word => {}
            Kind::Space => at_start |= token.is_newline(),
            Kind::Punct => {
                if token.is_punct(SENTENCE_END) {
                    at_start = true;
                } else if !token.is_punct(&['"', '\'', '(', '[', '\u{201C}', '\u{2018}', '¿', '¡'])
                {
                    at_start = false;
                }
            }
        }
    }
    join(&tokens)
}

#[cfg(test)]
mod tests {
    use super::super::dictionary::tests::entry;
    use super::*;
    use GroupType::{Email, Messages, Writing};
    use WritingStyle::{Casual, Excited, Formal, VeryCasual};

    #[test]
    fn styles() {
        let dictionary = [entry("Tiny Wispr", None, 1), entry("Anna", None, 2)];
        let cases: &[(WritingStyle, GroupType, &str, &str)] = &[
            (Formal, Messages, "See you at noon.", "See you at noon."),
            (Formal, Writing, "See you at noon", "See you at noon."),
            (Formal, Writing, "Thanks", "Thanks"),
            (
                Formal,
                Writing,
                "Is it done? Yes it is",
                "Is it done? Yes it is.",
            ),
            (
                Formal,
                Writing,
                "Open src/main.rs now",
                "Open src/main.rs now",
            ),
            (
                Formal,
                Email,
                "Hi Anna,\n\nSee you at noon",
                "Hi Anna,\n\nSee you at noon.",
            ),
            (Casual, Messages, "See you at noon.", "See you at noon"),
            (
                Casual,
                Messages,
                "Done. Shipping it now.",
                "Done. Shipping it now",
            ),
            (Casual, Messages, "Are you free?", "Are you free?"),
            (Casual, Messages, "That's great!", "That's great!"),
            (Casual, Email, "See you at noon.", "See you at noon."),
            (Casual, Writing, "See you at noon.", "See you at noon."),
            (Casual, Messages, "Meet at 5 p.m.", "Meet at 5 p.m."),
            (
                Casual,
                Messages,
                "Bring snacks, drinks, etc.",
                "Bring snacks, drinks, etc.",
            ),
            (Casual, Messages, "Wait for it...", "Wait for it..."),
            (Casual, Messages, "Visit example.com.", "Visit example.com."),
            (Casual, Messages, "Mail me at a@b.co.", "Mail me at a@b.co."),
            (Casual, Messages, "He said \"no.\"", "He said \"no.\""),
            (
                Casual,
                Messages,
                "First.\n\nSecond line here.\n",
                "First.\n\nSecond line here\n",
            ),
            (Casual, Messages, &"One. ".repeat(11), &"One. ".repeat(11)),
            (
                VeryCasual,
                Messages,
                "Hey. How are you?",
                "hey. how are you?",
            ),
            (
                VeryCasual,
                Messages,
                "Sure. I'll be there.",
                "sure. I'll be there",
            ),
            (VeryCasual, Messages, "I think so.", "I think so"),
            (
                VeryCasual,
                Messages,
                "NASA called. Anna too.",
                "NASA called. Anna too",
            ),
            (
                VeryCasual,
                Messages,
                "Tiny Wispr works. Great.",
                "Tiny Wispr works. great",
            ),
            (
                VeryCasual,
                Messages,
                "Example.com is down.",
                "Example.com is down",
            ),
            (
                VeryCasual,
                Messages,
                "Line one\nNext line",
                "line one\nnext line",
            ),
            (
                VeryCasual,
                Messages,
                "\"Hello,\" she said.",
                "\"hello,\" she said",
            ),
            (VeryCasual, Messages, "¿Qué tal? Bien.", "¿qué tal? bien"),
            (VeryCasual, Messages, "iPhone time.", "iPhone time"),
            (
                VeryCasual,
                Writing,
                "Hey. How are you?",
                "hey. how are you?",
            ),
            (Excited, Messages, "We shipped it.", "We shipped it!"),
            (
                Excited,
                Email,
                "Thanks. See you soon.",
                "Thanks. See you soon!",
            ),
            (Excited, Writing, "Is it ready?", "Is it ready?"),
            (Excited, Writing, "Wow!", "Wow!"),
            (Excited, Writing, "Go to example.com.", "Go to example.com."),
            (Excited, Writing, "See you at 9 a.m.", "See you at 9 a.m."),
            (Excited, Writing, "Wait...", "Wait..."),
            (Excited, Messages, "We shipped it", "We shipped it!"),
            (Excited, Messages, "We shipped it.", "We shipped it!"),
            (Formal, Writing, "", ""),
            (Casual, Messages, "Danke, bis später.", "Danke, bis später"),
            (
                Formal,
                Messages,
                "Can you review the PR",
                "Can you review the PR.",
            ),
            (Formal, Writing, "Sounds good", "Sounds good"),
            (Formal, Writing, "The total is 42", "The total is 42."),
            (Formal, Writing, "Dear Anna,", "Dear Anna,"),
            (
                Formal,
                Email,
                "See https://example.com for details",
                "See https://example.com for details",
            ),
            (Formal, Writing, "東京に行きます", "東京に行きます"),
            (
                Casual,
                Messages,
                "Done.\n\nThanks for waiting.",
                "Done.\n\nThanks for waiting",
            ),
            (Casual, Messages, "Call me at 5.", "Call me at 5"),
            (
                Casual,
                Messages,
                "It's at ~/notes.txt.",
                "It's at ~/notes.txt.",
            ),
            (
                Casual,
                Messages,
                "We moved it to Friday (finally).",
                "We moved it to Friday (finally)",
            ),
            (
                VeryCasual,
                Messages,
                "OK. I'm on my way.",
                "OK. I'm on my way",
            ),
            (
                VeryCasual,
                Messages,
                "Hey Anna. See you at 5.",
                "hey Anna. see you at 5",
            ),
            (
                VeryCasual,
                Messages,
                "Check https://Example.com now.",
                "check https://Example.com now",
            ),
            (
                VeryCasual,
                Messages,
                "Wait! Really? Yes.",
                "wait! really? yes",
            ),
            (VeryCasual, Email, "Hey there friend", "hey there friend"),
            (
                Excited,
                Messages,
                "We shipped the new release",
                "We shipped the new release!",
            ),
            (
                Excited,
                Email,
                "Great news. Did we win?",
                "Great news. Did we win?",
            ),
            (Excited, Messages, "Thanks!", "Thanks!"),
            (Excited, Messages, "Thanks", "Thanks"),
            (
                Excited,
                Writing,
                "Hi team,\n\nThe launch went well.",
                "Hi team,\n\nThe launch went well!",
            ),
            (
                Excited,
                Writing,
                "See the file at /tmp/out.log.",
                "See the file at /tmp/out.log.",
            ),
            (Excited, Email, "Wir sind fertig.", "Wir sind fertig!"),
            (
                VeryCasual,
                Messages,
                "Ça va. Très bien.",
                "ça va. très bien",
            ),
        ];
        for &(style, group_type, input, want) in cases {
            assert_eq!(
                apply_style_with(input, style, group_type, &dictionary),
                want,
                "{style:?} {group_type:?} {input:?}"
            );
        }
    }

    #[test]
    fn counts_sentences() {
        assert_eq!(sentence_count("One. Two? Three!"), 3);
        assert_eq!(sentence_count("One. Two"), 2);
        assert_eq!(sentence_count("Wait... what"), 1);
        assert_eq!(sentence_count(""), 1);
    }
}
