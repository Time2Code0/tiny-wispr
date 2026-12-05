//! Project file names in Developer groups: a spoken file name gets the
//! file's exact spelling, and "at" before one makes a file mention.

use std::collections::HashMap;

use super::developer::{Coded, Piece};
use super::names::Names;
use super::words::{Kind, tokenize};

/// A phrase is one to this many words.
const MAX_WORDS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Unit {
    Word(String),
    Code(String),
    Space(String),
    Other(String),
}

impl Unit {
    pub(super) fn text(&self) -> &str {
        match self {
            Unit::Word(t) | Unit::Code(t) | Unit::Space(t) | Unit::Other(t) => t,
        }
    }

    fn is_name_part(&self) -> bool {
        matches!(self, Unit::Word(_) | Unit::Code(_))
    }

    fn is_at(&self) -> bool {
        matches!(self, Unit::Word(w) if w.eq_ignore_ascii_case("at"))
    }
}

pub(super) fn units(pieces: Vec<Piece>) -> Vec<Unit> {
    let mut units = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Code(code) => units.push(Unit::Code(code)),
            Piece::Text(text) => {
                for token in tokenize(&text) {
                    let t = token.text.clone().into_owned();
                    units.push(match token.kind {
                        Kind::Word => Unit::Word(t),
                        Kind::Space if token.is_inline_space() => Unit::Space(t),
                        _ => Unit::Other(t),
                    });
                }
            }
        }
    }
    units
}

/// The Project's files by name.
struct Files<'a> {
    paths: &'a [String],
    names: Names<'a>,
    by_name: HashMap<&'a str, Vec<&'a str>>,
}

/// What a spoken file name stands for.
struct FileMatch {
    /// The name as spelled in the Project, with as many folders as spoken.
    name: String,
    /// Every file with that name.
    paths: Vec<String>,
    distance: usize,
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The last `n` parts of `path`, if it has that many.
fn tail(path: &str, n: usize) -> Option<&str> {
    if n == 1 {
        return Some(file_name(path));
    }
    let mut cut = path.len();
    for _ in 1..n {
        cut = path[..cut].rfind('/')?;
    }
    Some(
        path[..cut]
            .rfind('/')
            .map_or(path, |start| &path[start + 1..]),
    )
}

fn extension(name: &str) -> Option<String> {
    let name = file_name(name);
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty()).then(|| ext.to_lowercase())
}

impl<'a> Files<'a> {
    fn new(paths: &'a [String]) -> Self {
        let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
        for path in paths {
            by_name.entry(file_name(path)).or_default().push(path);
        }
        Self {
            paths,
            names: Names::new(paths.iter().map(|p| file_name(p))),
            by_name,
        }
    }

    fn find(&self, phrase: &str) -> Option<FileMatch> {
        let parts = phrase.matches('/').count() + 1;
        let found = if parts == 1 {
            self.names.find(phrase)?
        } else {
            Names::new(self.paths.iter().filter_map(|p| tail(p, parts))).find(phrase)?
        };
        let spoken = extension(phrase);
        let names: Vec<&str> = found
            .names
            .into_iter()
            .filter(|name| spoken.is_none() || extension(name) == spoken)
            .collect();
        // Names that differ only in their symbols or case: can't tell which.
        let [name] = names.as_slice() else {
            return None;
        };
        let paths = if parts == 1 {
            self.by_name.get(name).cloned().unwrap_or_default()
        } else {
            let tails = self.paths.iter().filter(|p| tail(p, parts) == Some(name));
            tails.map(String::as_str).collect()
        };
        Some(FileMatch {
            name: (*name).to_owned(),
            paths: paths.into_iter().map(str::to_owned).collect(),
            distance: found.distance,
        })
    }
}

/// Up to `max` file names for Whisper's vocabulary and Polish's names to
/// keep: those whose spelling a model wouldn't guess (capitals, `-` or `_`),
/// the shallowest first.
pub fn project_vocabulary(paths: &[String], max: usize) -> Vec<String> {
    let mut by_depth: Vec<(usize, &str)> = paths
        .iter()
        .map(|p| (p.matches('/').count(), file_name(p)))
        .filter(|(_, name)| {
            let stem = name.rsplit_once('.').map_or(*name, |(stem, _)| stem);
            !stem.is_empty() && stem.contains(|c: char| c.is_uppercase() || c == '-' || c == '_')
        })
        .collect();
    by_depth.sort_by_key(|(depth, _)| *depth);
    let mut names: Vec<String> = Vec::new();
    for (_, name) in by_depth {
        if names.len() == max {
            break;
        }
        if !names.iter().any(|n| n == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// A run of units that names a file or skill.
pub(super) struct Span {
    /// The first unit replaced, an "at" included.
    pub start: usize,
    pub end: usize,
    pub words: usize,
    pub text: String,
    pub distance: usize,
}

/// Spoken file names in `coded` spelled as in the Project, as code. Returns
/// how many it spelled.
pub(crate) fn name_files(coded: Coded, paths: &[String]) -> (Coded, u32) {
    if paths.is_empty() {
        return (coded, 0);
    }
    let files = Files::new(paths);
    let units = units(coded.pieces);
    let mut spans = Vec::new();
    for start in 0..units.len() {
        if !units[start].is_name_part() || units[start].is_at() {
            continue;
        }
        // "at" before the phrase, past one space.
        let at = start
            .checked_sub(2)
            .filter(|&i| matches!(units[i + 1], Unit::Space(_)) && units[i].is_at());
        let mention = at.is_some() || matches!(&units[start], Unit::Code(c) if c.starts_with('@'));
        let mut end = start;
        let mut words = 0;
        let mut has_code = false;
        while words < MAX_WORDS && units.get(end).is_some_and(Unit::is_name_part) {
            if let Unit::Code(code) = &units[end] {
                if end > start && code.starts_with('@') {
                    break;
                }
                has_code = true;
            }
            words += 1;
            end += 1;
            if has_code || at.is_some() {
                let phrase: String = units[start..end].iter().map(Unit::text).collect();
                let phrase = phrase.strip_prefix('@').unwrap_or(&phrase);
                if let Some(found) = files.find(phrase) {
                    let text = match found.paths.as_slice() {
                        [only] if mention => format!("@{only}"),
                        _ if mention => format!("@{}", file_name(&found.name)),
                        _ => found.name,
                    };
                    spans.push(Span {
                        start: at.unwrap_or(start),
                        end,
                        words,
                        text,
                        distance: found.distance,
                    });
                }
            }
            if !matches!(units.get(end), Some(Unit::Space(_))) {
                break;
            }
            end += 1;
        }
    }
    let (pieces, named) = replace(&units, spans);
    (
        Coded {
            pieces,
            count: coded.count,
        },
        named,
    )
}

/// `units` with the best of `spans` that don't overlap as code. Returns how
/// many changed what was said.
pub(super) fn replace(units: &[Unit], mut spans: Vec<Span>) -> (Vec<Piece>, u32) {
    // The closest matches first, then the longest.
    spans.sort_by_key(|s| (s.distance, std::cmp::Reverse(s.words), s.start));
    let mut taken = vec![false; units.len()];
    let mut chosen = Vec::new();
    for span in spans {
        if taken[span.start..span.end].iter().any(|&t| t) {
            continue;
        }
        taken[span.start..span.end]
            .iter_mut()
            .for_each(|t| *t = true);
        chosen.push(span);
    }
    chosen.sort_by_key(|s| s.start);
    let mut named = 0;
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut chosen = chosen.into_iter().peekable();
    let mut i = 0;
    while i < units.len() {
        if let Some(span) = chosen.next_if(|s| s.start == i) {
            let spoken: String = units[span.start..span.end].iter().map(Unit::text).collect();
            named += u32::from(spoken != span.text);
            if !text.is_empty() {
                pieces.push(Piece::Text(std::mem::take(&mut text)));
            }
            pieces.push(Piece::Code(span.text));
            i = span.end;
            continue;
        }
        match &units[i] {
            Unit::Code(code) => {
                if !text.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(Piece::Code(code.clone()));
            }
            unit => text.push_str(unit.text()),
        }
        i += 1;
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    (pieces, named)
}

#[cfg(test)]
mod tests {
    use crate::groups::GroupType;
    use crate::text::pipeline::{PipelineContext, run, run_with_fixes};
    use crate::text::{CleanupLevel, WritingStyle};

    const FILES: &[&str] = &[
        "src/lib/ipc/ipcTypes.ts",
        "src/main.tsx",
        "src/index.ts",
        "scripts/index.ts",
        "src-tauri/src/lib.rs",
        "README.md",
        "Dockerfile",
    ];

    fn files() -> Vec<String> {
        FILES.iter().map(|&f| f.to_owned()).collect()
    }

    fn ctx(group_type: GroupType, files: &[String]) -> PipelineContext<'_> {
        PipelineContext {
            level: CleanupLevel::Light,
            style: WritingStyle::Formal,
            group_type,
            dictionary: &[],
            snippets: &[],
            project_files: files,
            skill_names: &[],
        }
    }

    #[test]
    fn spoken_file_names_get_the_exact_spelling() {
        let files = files();
        let c = ctx(GroupType::Developer, &files);
        let cases = [
            ("Fix ipc types dot ts.", "fix ipcTypes.ts"),
            ("Open readme dot md.", "open README.md"),
            ("Open lip dot rs.", "open lib.rs"),
            (
                "Open lib slash ipc slash ipc types dot ts.",
                "open lib/ipc/ipcTypes.ts",
            ),
            // No such file: nothing is invented.
            ("Open types dot ts.", "open types.ts"),
            ("Open index dot js.", "open index.js"),
            // Plain words without a spoken symbol stay words.
            ("The docker file is old.", "the docker file is old"),
        ];
        for (raw, want) in cases {
            assert_eq!(run(raw, &c), want, "{raw:?}");
        }
    }

    #[test]
    fn at_a_file_name_mentions_the_file() {
        let files = files();
        let c = ctx(GroupType::Developer, &files);
        let cases = [
            ("Look at main dot tsx.", "look @src/main.tsx"),
            (
                "Please read at ipc types dot ts.",
                "please read @src/lib/ipc/ipcTypes.ts",
            ),
            ("Look at docker file.", "look @Dockerfile"),
            // Two files have that name.
            ("At index dot ts, add a test.", "@index.ts, add a test"),
            // No such file: the mention stays as spoken.
            ("Look at app dot ts.", "look @app.ts"),
            ("Meet at noon.", "meet at noon"),
        ];
        for (raw, want) in cases {
            assert_eq!(run(raw, &c), want, "{raw:?}");
        }
    }

    #[test]
    fn file_names_count_as_commands() {
        let files = files();
        let c = ctx(GroupType::Developer, &files);
        let fixes = run_with_fixes("fix ipc types dot ts", &c).fixes;
        assert_eq!(fixes.spoken_commands, 2);
    }

    #[test]
    fn names_with_their_own_spelling_teach_the_models() {
        let paths: Vec<String> = [
            "src/lib/ipc/ipcTypes.ts",
            "README.md",
            "src/index.ts",
            "scripts/make-speech-fixture.sh",
            "docs/README.md",
            "src/main.tsx",
            "crates/tw_core/Cargo.toml",
        ]
        .iter()
        .map(|&p| p.to_owned())
        .collect();
        assert_eq!(
            super::project_vocabulary(&paths, 10),
            [
                "README.md",
                "make-speech-fixture.sh",
                "Cargo.toml",
                "ipcTypes.ts"
            ]
        );
        assert_eq!(super::project_vocabulary(&paths, 1), ["README.md"]);
    }

    #[test]
    fn only_developer_groups_use_project_files() {
        let files = files();
        let c = ctx(GroupType::Writing, &files);
        assert_eq!(run("Fix ipc types dot ts.", &c), "Fix ipc types dot ts.");
        let none = ctx(GroupType::Developer, &[]);
        assert_eq!(run("Fix ipc types dot ts.", &none), "fix ipc types.ts");
    }
}
