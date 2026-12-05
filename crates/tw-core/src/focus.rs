//! The focused text field as the OS reports it: whether it takes text, and
//! the text around the cursor. Read for one Dictation, kept in memory only
//! and never written to history or disk.

use serde::{Deserialize, Serialize};

/// Characters kept on each side of the cursor or selection.
pub const CONTEXT_CHARS: usize = 500;

/// The selection is kept whole up to this many characters, for Command
/// Mode; Polish sees only the first [`CONTEXT_CHARS`].
pub const MAX_SELECTION_CHARS: usize = 20_000;

/// Whether the focused element takes typed text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Editable {
    Yes,
    No,
    /// The app doesn't say, or the OS can't be asked.
    #[default]
    Unknown,
}

/// The text before the cursor, the selection and the text after.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorContext {
    pub before: String,
    pub selection: String,
    pub after: String,
}

impl CursorContext {
    /// Caps each part: the end of `before`, the start of `after`, and the
    /// selection up to [`MAX_SELECTION_CHARS`].
    pub fn new(before: &str, selection: &str, after: &str) -> Self {
        Self {
            before: last_chars(before, CONTEXT_CHARS).to_owned(),
            selection: first_chars(selection, MAX_SELECTION_CHARS).to_owned(),
            after: first_chars(after, CONTEXT_CHARS).to_owned(),
        }
    }

    /// The field's whole text with the selection at `start` (in chars) and
    /// `len` chars long; a cursor when `len` is 0. Out-of-range values are
    /// clamped.
    pub fn from_value(value: &str, start: usize, len: usize) -> Self {
        let at = |n: usize| value.char_indices().nth(n).map_or(value.len(), |(i, _)| i);
        let (from, to) = (at(start), at(start.saturating_add(len)));
        Self::new(&value[..from], &value[from..to], &value[to..])
    }

    /// What Polish sees: the selection cut to [`CONTEXT_CHARS`] too, and
    /// `None` when there is no text at all.
    pub fn for_polish(&self) -> Option<Self> {
        let context = Self {
            before: self.before.clone(),
            selection: first_chars(&self.selection, CONTEXT_CHARS).to_owned(),
            after: self.after.clone(),
        };
        (!context.is_blank()).then_some(context)
    }

    pub fn is_blank(&self) -> bool {
        [&self.before, &self.selection, &self.after]
            .iter()
            .all(|part| part.trim().is_empty())
    }
}

/// The focused element, read once per Dictation.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusedField {
    pub editable: Editable,
    /// `None` when the app doesn't expose the field's text (or it is a
    /// password field). With `Some`, an empty selection means nothing is
    /// selected.
    pub around: Option<CursorContext>,
}

impl FocusedField {
    /// Can't tell: no permission, no API, or the app doesn't report fields.
    pub fn unknown() -> Self {
        Self::default()
    }
}

fn first_chars(text: &str, n: usize) -> &str {
    text.char_indices().nth(n).map_or(text, |(i, _)| &text[..i])
}

fn last_chars(text: &str, n: usize) -> &str {
    let count = text.chars().count();
    if count <= n {
        return text;
    }
    text.char_indices()
        .nth(count - n)
        .map_or(text, |(i, _)| &text[i..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_text_nearest_the_cursor() {
        let before = format!("{}Amelia wrote ", "x".repeat(600));
        let after = format!(" and then{}", "y".repeat(600));
        let context = CursorContext::new(&before, "", &after);
        assert_eq!(context.before.chars().count(), CONTEXT_CHARS);
        assert!(context.before.ends_with("Amelia wrote "));
        assert_eq!(context.after.chars().count(), CONTEXT_CHARS);
        assert!(context.after.starts_with(" and then"));
    }

    #[test]
    fn splits_a_value_at_the_selection_in_characters() {
        let context = CursorContext::from_value("Grüße an Zoë und Amelia", 9, 3);
        assert_eq!(context.before, "Grüße an ");
        assert_eq!(context.selection, "Zoë");
        assert_eq!(context.after, " und Amelia");
        let cursor = CursorContext::from_value("abc", 10, 5);
        assert_eq!(cursor.before, "abc");
        assert_eq!(cursor.selection, "");
    }

    #[test]
    fn polish_sees_a_capped_selection_and_nothing_when_blank() {
        let context = CursorContext::new("", &"z".repeat(2_000), "");
        assert_eq!(context.selection.chars().count(), 2_000);
        let polish = context.for_polish().expect("has text");
        assert_eq!(polish.selection.chars().count(), CONTEXT_CHARS);
        assert_eq!(CursorContext::new(" ", "", "\n").for_polish(), None);
    }

    #[test]
    fn unknown_is_the_default() {
        assert_eq!(FocusedField::unknown().editable, Editable::Unknown);
        assert_eq!(FocusedField::unknown().around, None);
    }
}
