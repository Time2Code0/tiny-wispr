//! Skill names in Developer groups: "slash code review" invokes the skill
//! `/code-review`, and "the code review skill" names it.

use super::developer::Coded;
use super::names::Names;
use super::project::{Span, Unit, replace, units};

/// A skill name is one to this many spoken words.
const MAX_WORDS: usize = 4;
/// "slash" and up to this many words ending a sentence make a command when
/// no skill matches.
const MAX_COMMAND_WORDS: usize = 3;

/// The skill name `phrase` stands for, and how far it is from it.
fn find(skills: &Names<'_>, phrase: &str) -> Option<(String, usize)> {
    let found = skills.find(phrase)?;
    let [name] = found.names.as_slice() else {
        return None;
    };
    Some(((*name).to_owned(), found.distance))
}

/// The closest of the phrases made of `units[start..]` and more words, as
/// `(end, words, name, distance)`.
fn best(
    skills: &Names<'_>,
    units: &[Unit],
    first: &str,
    ends: &[usize],
) -> Option<(usize, usize, String, usize)> {
    let mut best: Option<(usize, usize, String, usize)> = None;
    let mut phrase = first.to_owned();
    for (n, &end) in ends.iter().enumerate() {
        if n > 0 {
            phrase.push(' ');
            phrase.push_str(units[end - 1].text());
        }
        if let Some((name, distance)) = find(skills, &phrase)
            && best.as_ref().is_none_or(|b| distance <= b.3)
        {
            best = Some((end, n + 1, name, distance));
        }
    }
    best
}

fn is_word(unit: Option<&Unit>) -> bool {
    matches!(unit, Some(Unit::Word(_)))
}

fn is_space(unit: Option<&Unit>) -> bool {
    matches!(unit, Some(Unit::Space(_)))
}

/// A sentence ends after the unit before `i`.
fn ends_sentence(units: &[Unit], i: usize) -> bool {
    match units.get(i) {
        None => true,
        Some(Unit::Other(t)) => t.starts_with(['.', '!', '?', '\n']),
        Some(_) => false,
    }
}

/// "slash code review" as `/code-review`, and "run slash code review" as
/// "run `/code-review`" when it names a skill.
fn slash(skills: &Names<'_>, units: &[Unit], i: usize) -> Option<Span> {
    let Some(Unit::Code(code)) = units.get(i) else {
        return None;
    };
    // The developer rules joined "run slash code" into `run/code`.
    let (before, first) = code.split_once('/')?;
    if !before.chars().all(char::is_alphanumeric) || first.contains('/') {
        return None;
    }
    let is_name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | ':');
    if first.is_empty() || !first.chars().all(is_name) {
        return None;
    }
    // Where the phrase ends with each added word.
    let mut ends = vec![i + 1];
    while ends.len() < MAX_WORDS {
        let end = ends[ends.len() - 1];
        if !(is_space(units.get(end)) && is_word(units.get(end + 1))) {
            break;
        }
        ends.push(end + 2);
    }
    if let Some((end, words, name, distance)) = best(skills, units, first, &ends) {
        let text = if before.is_empty() {
            format!("/{name}")
        } else {
            format!("{before} /{name}")
        };
        return Some(Span {
            start: i,
            end,
            words,
            text,
            distance,
        });
    }
    if !before.is_empty() {
        return None;
    }
    let end = ends[ends.len() - 1];
    if ends.len() < 2 || ends.len() > MAX_COMMAND_WORDS || !ends_sentence(units, end) {
        return None;
    }
    let words: Vec<String> = std::iter::once(first)
        .chain(ends[1..].iter().map(|&e| units[e - 1].text()))
        .map(str::to_lowercase)
        .collect();
    Some(Span {
        start: i,
        end,
        words: ends.len(),
        text: format!("/{}", words.join("-")),
        distance: usize::MAX,
    })
}

/// "the code review skill" as "the `code-review` skill".
fn named(skills: &Names<'_>, units: &[Unit], i: usize) -> Option<Span> {
    let Some(Unit::Word(word)) = units.get(i) else {
        return None;
    };
    if !word.eq_ignore_ascii_case("skill") || i < 2 || !is_space(units.get(i - 1)) {
        return None;
    }
    let is_part = |unit: &Unit| match unit {
        Unit::Word(_) => true,
        Unit::Code(code) => !code.starts_with(['/', '@']),
        _ => false,
    };
    // Where the phrase starts with each added word, nearest first.
    let mut starts = vec![i - 2];
    while starts.len() < MAX_WORDS {
        let start = starts[starts.len() - 1];
        if !(start >= 2 && is_space(units.get(start - 1)) && is_part(&units[start - 2])) {
            break;
        }
        starts.push(start - 2);
    }
    if !is_part(&units[i - 2]) {
        return None;
    }
    let mut best: Option<Span> = None;
    for (n, &start) in starts.iter().enumerate() {
        let phrase: String = units[start..i - 1].iter().map(Unit::text).collect();
        if let Some((name, distance)) = find(skills, &phrase)
            && best.as_ref().is_none_or(|b| distance <= b.distance)
        {
            best = Some(Span {
                start,
                end: i - 1,
                words: n + 1,
                text: name,
                distance,
            });
        }
    }
    best
}

/// Spoken skill names in `coded` spelled as the skill is, as code. Returns
/// how many it spelled.
pub(crate) fn name_skills(coded: Coded, skills: &[String]) -> (Coded, u32) {
    let names = Names::new(skills.iter().map(String::as_str));
    let units = units(coded.pieces);
    let spans: Vec<Span> = (0..units.len())
        .filter_map(|i| slash(&names, &units, i).or_else(|| named(&names, &units, i)))
        .collect();
    let (pieces, named) = replace(&units, spans);
    (
        Coded {
            pieces,
            count: coded.count,
        },
        named,
    )
}

#[cfg(test)]
mod tests {
    use crate::groups::GroupType;
    use crate::text::pipeline::{PipelineContext, run, run_with_fixes};
    use crate::text::{CleanupLevel, WritingStyle};

    const SKILLS: &[&str] = &["code-review", "tdd", "security-review", "pr"];

    fn skills() -> Vec<String> {
        SKILLS.iter().map(|&s| s.to_owned()).collect()
    }

    fn ctx(group_type: GroupType, skills: &[String]) -> PipelineContext<'_> {
        PipelineContext {
            level: CleanupLevel::Light,
            style: WritingStyle::Formal,
            group_type,
            dictionary: &[],
            snippets: &[],
            project_files: &[],
            skill_names: skills,
        }
    }

    #[test]
    fn slash_and_a_skill_name_invokes_the_skill() {
        let skills = skills();
        let c = ctx(GroupType::Developer, &skills);
        let cases = [
            ("Slash code review.", "/code-review"),
            ("slash code reviews", "/code-review"),
            (
                "Slash code review the auth changes.",
                "/code-review the auth changes",
            ),
            (
                "Done. Slash security review now.",
                "done. /security-review now",
            ),
            ("slash TDD", "/tdd"),
            // No such skill: a command built from the words.
            ("Slash fix bug.", "/fix-bug"),
            ("slash help", "/help"),
            ("Slash Deploy Staging App", "/deploy-staging-app"),
            // Too many words to be a command, or more after it: the first word.
            ("slash review the auth module", "/review the auth module"),
            ("Slash deploy, then wait.", "/deploy, then wait"),
            // Mid-sentence, a real skill is invoked.
            ("Run slash code review.", "run /code-review"),
            ("Then slash TDD on it", "then /tdd on it"),
            ("src slash code review", "src /code-review"),
            // Not a skill: a path.
            ("src slash lib", "src/lib"),
            ("run slash deploy", "run/deploy"),
        ];
        for (raw, want) in cases {
            assert_eq!(run(raw, &c), want, "{raw:?}");
        }
    }

    #[test]
    fn a_named_skill_gets_its_exact_name() {
        let skills = skills();
        let c = ctx(GroupType::Developer, &skills);
        let cases = [
            ("Use the code review skill.", "use the code-review skill"),
            (
                "Run the security reviews skill on this.",
                "run the security-review skill on this",
            ),
            ("Try the TDD skill", "try the tdd skill"),
            // No such skill: the words stay.
            ("Use the deploy skill.", "use the deploy skill"),
            ("That takes skill.", "that takes skill"),
            // Without "skill" the words stay words.
            ("Do a code review.", "do a code review"),
        ];
        for (raw, want) in cases {
            assert_eq!(run(raw, &c), want, "{raw:?}");
        }
    }

    #[test]
    fn skill_names_count_as_commands() {
        let skills = skills();
        let c = ctx(GroupType::Developer, &skills);
        let fixes = run_with_fixes("use the code review skill", &c).fixes;
        assert_eq!(fixes.spoken_commands, 1);
    }

    #[test]
    fn only_developer_groups_use_skill_names() {
        let skills = skills();
        let c = ctx(GroupType::Writing, &skills);
        assert_eq!(
            run("Use the code review skill.", &c),
            "Use the code review skill."
        );
    }
}
