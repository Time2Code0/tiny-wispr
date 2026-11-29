//! One **Command Mode** job: the spoken instruction through Whisper, then the
//! language model applies it to the selected text, whose replacement the
//! machine inserts. With nothing selected the model writes new text, which
//! goes in at the cursor.

use std::sync::atomic::{AtomicBool, Ordering};

use tw_core::Editable;
use tw_core::dictation::machine::{Outcome, Problem, Transcript};
use tw_core::text::command::CommandRequest;
use tw_core::text::count_words;

use super::{Deps, Desktop, pipeline};

/// The selected text, and whether the focused field takes text. The
/// focused-field API answers first. When the app doesn't expose its text
/// (Electron apps, terminals, Google Docs), the selection is copied with the
/// copy shortcut and the clipboard put back. A field known not to take text
/// isn't copied from: the shortcut could copy files or other content there.
/// An empty string when nothing is selected.
pub fn read_selection(desktop: &dyn Desktop) -> (String, Editable) {
    let field = desktop.focused_field();
    let selection = match field.around {
        Some(around) => Some(around.selection),
        None if field.editable == Editable::No => None,
        None => desktop.copy_selection().unwrap_or_else(|err| {
            tracing::info!(%err, "could not copy the selection");
            None
        }),
    }
    .unwrap_or_default();
    let selection = if selection.trim().is_empty() {
        String::new()
    } else {
        selection
    };
    (selection, field.editable)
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
    if cancel.load(Ordering::SeqCst) {
        return None;
    }
    let (selection, editable) = read_selection(deps.desktop.as_ref());
    if !deps.polisher.active(&settings) {
        return Some(Outcome::Failed(Problem::Failed(
            "Command Mode needs a language model".to_owned(),
        )));
    }
    let app = deps.desktop.frontmost_app();
    let group = pipeline::group_of(&settings, app.as_ref());
    let request = CommandRequest {
        instruction: instruction.clone(),
        selection,
        style: group.style,
        group_type: group.group_type,
        vocabulary,
        instructions: pipeline::instruction_layers(deps, &settings, app.as_ref(), &group),
        write_in: group.write_in.clone(),
        reasoning_model: false,
    };
    if cancel.load(Ordering::SeqCst) {
        return None;
    }
    started(count_words(&request.selection));
    let answer = deps.polisher.command(&request, cancel);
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
        editable,
        fixes: 0,
    }))
}
