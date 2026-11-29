//! The steps of the dictation pipeline around Polish (ADR 0001).
//!
//! Order: Basic cleanup (`format_spoken`, `remove_fillers`) → `apply_dictionary`
//! → Developer rules (Developer groups only) → Snippets, each expansion and
//! each piece of code replaced by a placeholder → Polish (outside this module)
//! → `apply_dictionary` again → `finish_developer` (Developer groups only) →
//! expansions and code back → whitespace. Without a language model, or when
//! Polish fails, the Style rules run instead of Polish. At
//! [`CleanupLevel::None`] only the dictionary and snippets run.

use serde::{Deserialize, Serialize};

use super::polish::{self, PolishRequest};
use super::snippets::{Marked, is_placeholder};
use super::{CleanupLevel, DictionaryEntry, Snippet, WritingStyle};
use super::{developer, dictionary, fillers, project, skills, snippets, spoken, style};
use crate::groups::GroupType;

pub use super::developer::{finish_developer, format_developer};
pub use super::dictionary::apply_dictionary;
pub use super::fillers::remove_fillers;
pub use super::snippets::expand_snippets;
pub use super::spoken::format_spoken;
pub use super::style::{apply_style, apply_style_with};

/// Everything the rule-based pipeline needs for one dictation.
#[derive(Debug, Clone, Copy)]
pub struct PipelineContext<'a> {
    pub level: CleanupLevel,
    pub style: WritingStyle,
    pub group_type: GroupType,
    pub dictionary: &'a [DictionaryEntry],
    pub snippets: &'a [Snippet],
    /// The Project's files relative to its folder, `/` between folders.
    /// Empty without a Project or when the group doesn't use its file names.
    pub project_files: &'a [String],
    /// Skill and command names, without their `/`. Empty outside Developer
    /// groups.
    pub skill_names: &'a [String],
}

/// What the rule-based steps changed in one dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fixes {
    /// Spoken punctuation and line breaks turned into symbols.
    pub spoken_commands: u32,
    /// Fillers and stuttered words removed.
    pub fillers_removed: u32,
    /// Misspellings corrected and casing fixed from the dictionary.
    pub dictionary_fixes: u32,
    pub snippets_expanded: u32,
}

impl Fixes {
    /// The "fixes made" stat: words cleaned up and dictionary corrections.
    /// Commands and snippets are what the user asked for, not fixes.
    pub fn total(&self) -> u32 {
        self.fillers_removed + self.dictionary_fixes
    }
}

/// Text after some pipeline steps, with what they changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Processed {
    pub text: String,
    pub fixes: Fixes,
}

/// A dictation after the steps before Polish, ready to be polished in
/// parts or finished without the model.
pub struct Prepared<'a> {
    level: CleanupLevel,
    /// The whole dictation was a Snippet trigger: this is its expansion.
    alone: Option<&'a str>,
    /// The text with each expansion as a private-use character.
    marked: Marked<'a>,
    parts: Vec<Part>,
    fixes: Fixes,
}

/// One piece of the dictation for the model.
struct Part {
    marked: String,
    /// `marked` with placeholders the model can read.
    text: String,
    /// Each placeholder and the character it stands for in `marked`.
    placeholders: Vec<(String, char)>,
}

impl Part {
    fn new(marked: &str) -> Self {
        let mut text = String::with_capacity(marked.len());
        let mut placeholders = Vec::new();
        for c in marked.chars() {
            if is_placeholder(c) {
                let name = polish::placeholder(placeholders.len() + 1);
                text.push_str(&name);
                placeholders.push((name, c));
            } else {
                text.push(c);
            }
        }
        Self {
            marked: marked.to_owned(),
            text,
            placeholders,
        }
    }

    /// The model's answer with the characters back in place of the
    /// placeholders, or `None` when it lost or changed one.
    fn unmark(&self, answer: &str) -> Option<String> {
        let names: Vec<String> = self.placeholders.iter().map(|(n, _)| n.clone()).collect();
        polish::check_placeholders(&names, answer).ok()?;
        let mut text = answer.trim().to_owned();
        for (name, c) in &self.placeholders {
            text = text.replace(name.as_str(), &c.to_string());
        }
        Some(text)
    }
}

/// Basic cleanup, the dictionary and snippets: everything before Polish.
pub fn prepare<'a>(raw: &str, ctx: &PipelineContext<'a>) -> Prepared<'a> {
    let (text, spoken_commands, fillers_removed) = if ctx.level == CleanupLevel::None {
        (raw.to_owned(), 0, 0)
    } else {
        let (text, spoken_commands) = spoken::format(raw);
        let (text, fillers_removed) = fillers::remove(&text);
        (text, spoken_commands, fillers_removed)
    };
    let (text, dictionary_fixes) = dictionary::apply(&text, ctx.dictionary);
    let developer = developer_rules(ctx.group_type, ctx.level);
    let (text, code, developer_commands) = if developer {
        let coded = developer::code(&text, &dictionary::proper_nouns(ctx.dictionary));
        let (coded, named) = project::name_files(coded, ctx.project_files);
        let (coded, skills) = skills::name_skills(coded, ctx.skill_names);
        let count = coded.count + named + skills;
        let (text, code) = coded.mark();
        (text, code, count)
    } else {
        (text, Vec::new(), 0)
    };
    let alone = snippets::alone(&text, ctx.snippets);
    let mut marked = snippets::mark(&text, ctx.snippets);
    marked.code = code;
    let polish = alone.is_none() && polish::should_polish(&marked.text, ctx.level);
    let parts = if polish {
        polish::split_for_polish(&marked.text)
            .into_iter()
            .map(Part::new)
            .collect()
    } else {
        Vec::new()
    };
    Prepared {
        level: ctx.level,
        alone,
        fixes: Fixes {
            spoken_commands: spoken_commands + developer_commands,
            fillers_removed,
            dictionary_fixes,
            snippets_expanded: if alone.is_some() { 1 } else { marked.count },
        },
        marked,
        parts,
    }
}

impl Prepared<'_> {
    /// One request per part, each `base` with the part's text and
    /// placeholders. Empty when the dictation skips Polish: Cleanup level
    /// None, one or two words, or only a Snippet trigger.
    pub fn requests(&self, base: &PolishRequest) -> Vec<PolishRequest> {
        self.parts
            .iter()
            .map(|part| PolishRequest {
                text: part.text.clone(),
                placeholders: part.placeholders.iter().map(|(n, _)| n.clone()).collect(),
                ..base.clone()
            })
            .collect()
    }

    /// The text to insert. `answers` holds the model's answer to each
    /// request, `None` where it failed; any other length means no Polish. A
    /// part without a usable answer gets the Style rules instead, and so does
    /// the whole text when no part has one.
    pub fn finish(&self, answers: &[Option<String>], ctx: &PipelineContext<'_>) -> Processed {
        let text = if let Some(expansion) = self.alone {
            expansion.to_owned()
        } else if self.level == CleanupLevel::None {
            self.marked.restore(&self.marked.text)
        } else {
            let polished: Vec<Option<String>> = if answers.len() == self.parts.len() {
                self.parts
                    .iter()
                    .zip(answers)
                    .map(|(part, answer)| answer.as_deref().and_then(|a| part.unmark(a)))
                    .collect()
            } else {
                Vec::new()
            };
            let marked = if polished.iter().all(Option::is_none) {
                self.styled(&self.marked.text, ctx)
            } else {
                let parts: Vec<String> = self
                    .parts
                    .iter()
                    .zip(polished)
                    .map(|(part, answer)| match answer {
                        Some(text) => {
                            let (text, _) = dictionary::apply(&text, ctx.dictionary);
                            normalize_whitespace(&text)
                        }
                        None => self.styled(&part.marked, ctx),
                    })
                    .collect();
                parts.join("\n\n")
            };
            let marked = if developer_rules(ctx.group_type, ctx.level) {
                developer::finish_developer(&marked, ctx.dictionary)
            } else {
                marked
            };
            self.marked.restore(&marked)
        };
        Processed {
            text,
            fixes: self.fixes,
        }
    }

    /// The Style rules on marked text.
    fn styled(&self, marked: &str, ctx: &PipelineContext<'_>) -> String {
        let styled = style::apply_style_with(marked, ctx.style, ctx.group_type, ctx.dictionary);
        normalize_whitespace(&styled)
    }
}

/// Whether the developer rules run: spoken symbols, case commands, file and
/// skill names and the finishing rules, in a Developer group above Cleanup
/// level None.
pub fn developer_rules(group_type: GroupType, level: CleanupLevel) -> bool {
    group_type == GroupType::Developer && level != CleanupLevel::None
}

/// The whole pipeline without a language model.
pub fn run_with_fixes(raw: &str, ctx: &PipelineContext<'_>) -> Processed {
    prepare(raw, ctx).finish(&[], ctx)
}

/// Used by `test_polish`.
pub fn run(raw: &str, ctx: &PipelineContext<'_>) -> String {
    run_with_fixes(raw, ctx).text
}

/// Collapses runs of spaces inside a line and drops spaces at the start of
/// the text and at line ends. Line breaks and indentation stay.
fn normalize_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let body = line.trim_end_matches([' ', '\t']);
        let indent_len = body.len() - body.trim_start_matches([' ', '\t']).len();
        let (indent, rest) = body.split_at(if n == 0 { 0 } else { indent_len });
        out.push_str(indent);
        let mut prev_space = n == 0;
        for c in rest.chars() {
            let space = c == ' ' || c == '\t';
            if !(space && prev_space) {
                out.push(if space { ' ' } else { c });
            }
            prev_space = space;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::count_words;
    use super::super::dictionary::tests::entry;
    use super::*;

    fn snippet(trigger: &str, expansion: &str) -> Snippet {
        Snippet {
            id: trigger.into(),
            trigger: trigger.into(),
            expansion: expansion.into(),
            created_at: 1,
        }
    }

    fn ctx<'a>(
        level: CleanupLevel,
        style: WritingStyle,
        group_type: GroupType,
        dictionary: &'a [DictionaryEntry],
        snippets: &'a [Snippet],
    ) -> PipelineContext<'a> {
        PipelineContext {
            level,
            style,
            group_type,
            dictionary,
            snippets,
            project_files: &[],
            skill_names: &[],
        }
    }

    #[test]
    fn end_to_end() {
        use CleanupLevel::{Light, Medium, None as Raw};
        use GroupType::{Email, Messages, Writing};
        use WritingStyle::{Casual, Excited, Formal, VeryCasual};
        let dictionary = [
            entry("Kubernetes", Some("cooper netties"), 1),
            entry("Anna", None, 2),
        ];
        let snippets = [
            snippet("my sig", "Best,\nAmelia"),
            snippet("zoom link", "https://zoom.us/j/1  "),
            snippet("thx", "Thank you!"),
        ];
        let cases: &[(CleanupLevel, WritingStyle, GroupType, &str, &str)] = &[
            (Raw, Formal, Writing, "um hello there", "um hello there"),
            (
                Raw,
                Casual,
                Messages,
                "Um, ask anna comma okay.",
                "Um, ask Anna comma okay.",
            ),
            (Raw, Formal, Writing, "Zoom link.", "https://zoom.us/j/1  "),
            (
                Light,
                Formal,
                Writing,
                "Um, hello comma how are you question mark",
                "Hello, how are you?",
            ),
            (
                Light,
                Casual,
                Messages,
                "Um, ask anna if she's free period",
                "Ask Anna if she's free",
            ),
            (
                Light,
                VeryCasual,
                Messages,
                "Hey anna. Are we still on for tonight?",
                "hey Anna. are we still on for tonight?",
            ),
            (
                Light,
                Excited,
                Messages,
                "We, uh, deployed cooper netties period",
                "We deployed Kubernetes!",
            ),
            (
                Medium,
                Formal,
                Email,
                "Hi Anna comma new paragraph the the report is ready period new line my sig",
                "Hi Anna,\n\nThe report is ready.\nBest,\nAmelia",
            ),
            (
                Light,
                Casual,
                Messages,
                "Here's the zoom link.",
                "Here's the https://zoom.us/j/1  ",
            ),
            (Light, Formal, Writing, "My sig.", "Best,\nAmelia"),
            (
                Light,
                Formal,
                Writing,
                "Fine  then , I   guess",
                "Fine then, I guess.",
            ),
            (Light, Formal, Writing, "Thanks new line", "Thanks\n"),
            (Light, Formal, Writing, "Okay, thx.", "Okay, Thank you!"),
            (
                Light,
                Excited,
                Email,
                "Thanks period new line my sig",
                "Thanks.\nBest,\nAmelia",
            ),
            (
                Light,
                Formal,
                Writing,
                "Er ist nach Hause gegangen",
                "Er ist nach Hause gegangen.",
            ),
            (
                Light,
                Casual,
                Messages,
                "So, uh, the the cooper netties cluster is down period",
                "So the Kubernetes cluster is down",
            ),
            (
                Light,
                VeryCasual,
                Messages,
                "Um, I'll call anna later period",
                "I'll call Anna later",
            ),
            (
                Raw,
                Formal,
                Writing,
                "Ask anna about cooper netties",
                "Ask Anna about Kubernetes",
            ),
            (
                Light,
                Formal,
                Email,
                "Hi Anna comma new paragraph thanks for the update period new paragraph Best comma new line Amelia",
                "Hi Anna,\n\nThanks for the update.\n\nBest,\nAmelia",
            ),
            (
                Medium,
                Casual,
                Messages,
                "Can we, um, ship it today question mark",
                "Can we ship it today?",
            ),
            (
                Light,
                Excited,
                Messages,
                "Um. We hit our target period",
                "We hit our target!",
            ),
            (Light, Formal, Writing, "  hello   world  ", "hello world"),
            (
                Light,
                Formal,
                Writing,
                "Remove the comma after hello",
                "Remove the comma after hello.",
            ),
        ];
        for &(level, style, group_type, input, want) in cases {
            let c = ctx(level, style, group_type, &dictionary, &snippets);
            assert_eq!(
                run(input, &c),
                want,
                "{level:?} {style:?} {group_type:?} {input:?}"
            );
        }
    }

    fn base() -> PolishRequest {
        PolishRequest {
            text: String::new(),
            level: CleanupLevel::Light,
            style: WritingStyle::VeryCasual,
            group_type: GroupType::Messages,
            vocabulary: vec!["Tiny Wispr".into()],
            placeholders: vec![],
            cursor_context: None,
            instructions: Default::default(),
            write_in: None,
            reasoning_model: false,
        }
    }

    /// Prepares `raw`, answers each request with `answer` and finishes.
    fn polished(
        raw: &str,
        c: &PipelineContext<'_>,
        answer: impl Fn(&PolishRequest) -> Option<String>,
    ) -> (Vec<PolishRequest>, String) {
        let prepared = prepare(raw, c);
        let requests = prepared.requests(&base());
        let answers: Vec<_> = requests.iter().map(answer).collect();
        (requests, prepared.finish(&answers, c).text)
    }

    #[test]
    fn the_model_sees_the_dictionary_applied_and_snippets_as_placeholders() {
        let dictionary = [entry("Tiny Wispr", Some("tiny whisper"), 1)];
        let snippets = [
            snippet("calendar link", "https://cal.example.com/Amelia"),
            snippet("my sig", "Best,\nAmelia"),
        ];
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::VeryCasual,
            GroupType::Messages,
            &dictionary,
            &snippets,
        );
        let (requests, _) = polished(
            "Um, I built tiny whisper, book a time here calendar link period new line my sig",
            &c,
            |_| None,
        );
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].text,
            "I built Tiny Wispr, book a time here [[1]].\n[[2]]"
        );
        assert_eq!(requests[0].placeholders, ["[[1]]", "[[2]]"]);
        assert_eq!(requests[0].style, WritingStyle::VeryCasual);
        assert_eq!(requests[0].vocabulary, ["Tiny Wispr"]);
    }

    #[test]
    fn the_answer_gets_the_dictionary_again_and_the_expansions_back_but_no_style_rule() {
        let dictionary = [entry("Tiny Wispr", Some("tiny whisper"), 1)];
        let snippets = [snippet("calendar link", "https://cal.example.com/Amelia  ")];
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::VeryCasual,
            GroupType::Messages,
            &dictionary,
            &snippets,
        );
        let (_, text) = polished("I built tiny whisper, see calendar link", &c, |_| {
            Some("I built Tiny Whisper.  See [[1]]".into())
        });
        assert_eq!(
            text,
            "I built Tiny Wispr. See https://cal.example.com/Amelia  "
        );
    }

    #[test]
    fn developer_groups_turn_spoken_symbols_and_case_commands_into_code() {
        let dictionary = [entry("Kubernetes", Some("cooper netties"), 1)];
        let snippets = [snippet("my repo", "https://example.com/Amelia/app")];
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Formal,
            GroupType::Developer,
            &dictionary,
            &snippets,
        );
        let cases = [
            (
                "Open src slash lib slash ipc dot ts.",
                "open src/lib/ipc.ts",
            ),
            (
                "Um, rename camel case user id to snake case user id.",
                "rename userId to user_id",
            ),
            (
                "Cooper netties dot yaml is broken.",
                "Kubernetes.yaml is broken",
            ),
            ("Clone my repo.", "clone https://example.com/Amelia/app"),
            ("Is it “done”?", "is it \"done\"?"),
            (
                "Git push dash dash force, then check the logs.",
                "git push --force, then check the logs",
            ),
        ];
        for (raw, want) in cases {
            assert_eq!(run(raw, &c), want, "no model: {raw:?}");
        }
        let fixes = run_with_fixes("src slash lib and camel case user id", &c).fixes;
        assert_eq!(fixes.spoken_commands, 2);
    }

    #[test]
    fn the_model_cannot_undo_developer_rules() {
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Formal,
            GroupType::Developer,
            &[],
            &[],
        );
        let (requests, text) = polished(
            "Please open src slash lib dot ts and fix camel case user id.",
            &c,
            |_| Some("Please open [[1]] and fix [[2]].".into()),
        );
        assert_eq!(requests[0].text, "Please open [[1]] and fix [[2]].");
        assert_eq!(requests[0].placeholders, ["[[1]]", "[[2]]"]);
        assert_eq!(text, "please open src/lib.ts and fix userId");
        let (_, text) = polished("Please run the tests for me now.", &c, |_| {
            Some("“Please” run the tests for me now.".into())
        });
        assert_eq!(text, "\"please\" run the tests for me now");
        let (_, text) = polished("Please open src slash lib dot ts now.", &c, |_| {
            Some("Please open src/lib.ts now.".into())
        });
        assert_eq!(text, "please open src/lib.ts now", "lost placeholder");
    }

    #[test]
    fn symbol_words_stay_words_outside_developer_groups() {
        let raw =
            "Meet me at the dash, then dot the i, slash prices and star in camel case user id.";
        for group_type in [GroupType::Messages, GroupType::Email, GroupType::Writing] {
            let c = ctx(
                CleanupLevel::Light,
                WritingStyle::Formal,
                group_type,
                &[],
                &[],
            );
            assert_eq!(run(raw, &c), raw, "no model: {group_type:?}");
            let (requests, _) = polished(raw, &c, |_| None);
            assert_eq!(requests[0].text, raw, "model: {group_type:?}");
            assert!(requests[0].placeholders.is_empty());
        }
        let raw_level = ctx(
            CleanupLevel::None,
            WritingStyle::Formal,
            GroupType::Developer,
            &[],
            &[],
        );
        assert_eq!(run("src slash lib.", &raw_level), "src slash lib.");
    }

    #[test]
    fn every_failure_uses_the_text_before_polish_with_the_style_rules() {
        let snippets = [snippet("calendar link", "https://cal.example.com/Amelia")];
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::VeryCasual,
            GroupType::Messages,
            &[],
            &snippets,
        );
        let raw = "Um, Anna, book a time here, calendar link period";
        let want = "anna, book a time here, https://cal.example.com/Amelia";
        assert_eq!(run(raw, &c), want, "no model");
        let answers: [fn(&PolishRequest) -> Option<String>; 4] = [
            |_| None,
            |_| Some("Anna, book a time here.".into()),
            |_| Some("Anna, book a time here: [[1]] [[1]]".into()),
            |_| Some("Anna, book a time here: [1].".into()),
        ];
        for answer in answers {
            assert_eq!(polished(raw, &c, answer).1, want);
        }
    }

    #[test]
    fn some_dictations_skip_the_model() {
        let snippets = [snippet("calendar link", "https://cal.example.com/Amelia")];
        let light = ctx(
            CleanupLevel::Light,
            WritingStyle::Formal,
            GroupType::Writing,
            &[],
            &snippets,
        );
        let raw_level = PipelineContext {
            level: CleanupLevel::None,
            ..light
        };
        let cases = [
            ("Calendar link.", &light, "https://cal.example.com/Amelia"),
            ("Thanks, Anna", &light, "Thanks, Anna"),
            (
                "Thanks, calendar link",
                &light,
                "Thanks, https://cal.example.com/Amelia",
            ),
            (
                "um so we ship on friday",
                &raw_level,
                "um so we ship on friday",
            ),
        ];
        for (raw, c, want) in cases {
            let (requests, text) = polished(raw, c, |_| Some("Wrong.".into()));
            assert!(requests.is_empty(), "{raw:?}");
            assert_eq!(text, want, "{raw:?}");
        }
    }

    #[test]
    fn long_dictations_are_polished_part_by_part() {
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Excited,
            GroupType::Writing,
            &[],
            &[],
        );
        let sentence = "The garden project is on schedule and the benches arrive on Tuesday. ";
        let raw = sentence.repeat(60);
        let (requests, text) = polished(&raw, &c, |r| Some(r.text.to_uppercase()));
        assert!(requests.len() >= 10, "{}", requests.len());
        assert!(requests.iter().all(|r| count_words(&r.text) <= 100));
        let parts: Vec<&str> = text.split("\n\n").collect();
        assert_eq!(parts.len(), requests.len());
        assert!(parts.iter().all(|p| p.starts_with("THE GARDEN")));
        assert!(text.ends_with("TUESDAY."), "no style rule after the model");
    }

    #[test]
    fn a_rejected_part_falls_back_on_its_own() {
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Excited,
            GroupType::Writing,
            &[],
            &[],
        );
        let raw = "The garden project is on schedule and the benches arrive on Tuesday. ".repeat(8);
        let prepared = prepare(&raw, &c);
        let requests = prepared.requests(&base());
        assert_eq!(requests.len(), 2);
        let answers = [Some(requests[0].text.to_uppercase()), None];
        let text = prepared.finish(&answers, &c).text;
        let (first, second) = text.split_once("\n\n").unwrap();
        assert!(first.starts_with("THE GARDEN") && first.ends_with("TUESDAY."));
        assert!(
            second.starts_with("The garden") && second.ends_with("Tuesday!"),
            "{second:?}"
        );
    }

    #[test]
    fn reports_fixes() {
        let dictionary = [entry("Kubernetes", Some("cooper netties"), 1)];
        let snippets = [snippet("my sig", "Best")];
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Formal,
            GroupType::Writing,
            &dictionary,
            &snippets,
        );
        let out = run_with_fixes("Um, the the cooper netties cluster comma my sig", &c);
        assert_eq!(out.text, "The Kubernetes cluster, Best");
        assert_eq!(
            out.fixes,
            Fixes {
                spoken_commands: 1,
                fillers_removed: 2,
                dictionary_fixes: 1,
                snippets_expanded: 1,
            }
        );
        assert_eq!(out.fixes.total(), 3);
    }

    #[test]
    fn idempotent() {
        let dictionary = [entry("Kubernetes", Some("cooper netties"), 1)];
        let inputs = [
            "Um, hello comma how are you question mark",
            "The trial period ends on Friday",
            "So, uh, we deployed cooper netties period new paragraph next steps colon testing",
            "I I think the the plan is fine. Hmm.",
            "Setz hier ein Komma, dann einen Punkt.",
            "Hi Anna comma new paragraph thanks for the update period",
            "Wait... what question mark",
            "Email me at john@example.com period",
            "Hey. How are you? Um, see you soon.",
            "Ça va. Très bien, merci.",
        ];
        for style in [
            WritingStyle::Formal,
            WritingStyle::Casual,
            WritingStyle::VeryCasual,
            WritingStyle::Excited,
        ] {
            for group_type in GroupType::ALL {
                let c = ctx(CleanupLevel::Light, style, group_type, &dictionary, &[]);
                for input in inputs {
                    let once = run(input, &c);
                    assert_eq!(run(&once, &c), once, "{style:?} {group_type:?} {input:?}");
                }
            }
        }
    }

    #[test]
    fn never_adds_trailing_whitespace() {
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Casual,
            GroupType::Messages,
            &[],
            &[],
        );
        for input in ["Hello there.", "Hello um", "Hello comma", "Um."] {
            let out = run(input, &c);
            assert_eq!(out, out.trim_end(), "{input:?}");
        }
    }

    #[test]
    fn a_thousand_words_is_fast() {
        let dictionary: Vec<_> = (0..200)
            .map(|i| entry(&format!("Name{i}"), Some(&format!("nayme{i}")), i))
            .collect();
        let snippets: Vec<_> = (0..50)
            .map(|i| snippet(&format!("snip {i}"), "text"))
            .collect();
        let c = ctx(
            CleanupLevel::Light,
            WritingStyle::Casual,
            GroupType::Messages,
            &dictionary,
            &snippets,
        );
        let sentence = "So, um, I think the the nayme7 cluster comma which runs fine period ";
        let text = sentence.repeat(1_000 / 12 + 1);
        let start = Instant::now();
        let out = run(&text, &c);
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "{:?}",
            start.elapsed()
        );
        assert!(out.contains("Name7 cluster, which runs fine. So I think"));
    }
}
