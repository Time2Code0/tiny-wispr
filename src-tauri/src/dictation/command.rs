//! One **Command Mode** job: the spoken instruction through Whisper, then the
//! language model applies it to the selected text, whose replacement the
//! machine inserts.

use std::sync::atomic::{AtomicBool, Ordering};

use tw_core::dictation::machine::{Outcome, Problem, Transcript};
use tw_core::groups;
use tw_core::text::command::CommandRequest;
use tw_core::text::count_words;

use super::{Deps, Desktop, pipeline};

/// What the focused field says is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Text(String),
    /// The field exposes its text and nothing is selected.
    Empty,
    /// The app doesn't expose the field's text.
    Unknown,
}

/// Reads the selection through the focused-field API. A copy fallback for
/// [`Selection::Unknown`] belongs here, so every caller gets it.
pub fn read_selection(desktop: &dyn Desktop) -> Selection {
    match desktop.focused_field().around {
        None => Selection::Unknown,
        Some(around) if around.selection.trim().is_empty() => Selection::Empty,
        Some(around) => Selection::Text(around.selection),
    }
}

/// `None` when cancelled. `started` gets the selection's length in words
/// when the language model starts on it.
pub fn process(
    deps: &Deps,
    samples: &[f32],
    cancel: &AtomicBool,
    started: &dyn Fn(u32),
) -> Option<Outcome> {
    let settings = deps.data.settings.get();
    let vocabulary: Vec<String> = deps
        .data
        .dictionary
        .get()
        .iter()
        .map(|e| e.word.clone())
        .collect();
    let instruction = match pipeline::transcribe(deps, samples, cancel, &settings, &vocabulary) {
        Ok(raw) => raw,
        Err(outcome) => return outcome,
    };
    let selection = match read_selection(deps.desktop.as_ref()) {
        Selection::Text(text) => text,
        Selection::Empty | Selection::Unknown => {
            return Some(Outcome::Failed(Problem::NoSelection));
        }
    };
    if !deps.polisher.active(&settings) {
        return Some(Outcome::Failed(Problem::Failed(
            "Command Mode needs a language model".to_owned(),
        )));
    }
    let app = deps.desktop.frontmost_app();
    let group = app.as_ref().map_or_else(
        || groups::group_by_id(groups::OTHER_GROUP_ID, &settings.app_groups),
        |app| groups::group_for_app(app.id.as_deref(), &app.name, &settings.app_groups),
    );
    let request = CommandRequest {
        instruction: instruction.clone(),
        selection,
        style: group.style,
        group_type: group.group_type,
        vocabulary,
        instructions: deps.data.instructions.layers(),
        reasoning_model: false,
    };
    if cancel.load(Ordering::SeqCst) {
        return None;
    }
    started(count_words(&request.selection));
    let answer = deps.polisher.command(&request);
    if cancel.load(Ordering::SeqCst) {
        return None;
    }
    let Some(text) = answer else {
        return Some(Outcome::Failed(Problem::Failed(
            "Couldn't change the text".to_owned(),
        )));
    };
    Some(Outcome::Transcript(Transcript {
        raw: instruction,
        text,
        app,
        fixes: 0,
    }))
}
