//! Handing a job's text to the focused app.

use tw_core::dictation::machine::Delivery;
use tw_core::{Editable, Settings};

use super::Desktop;

/// Pastes `text`, or copies it and leaves it on the clipboard when the
/// focused field is known not to take text. When it is unknown, it pastes.
/// `terminal` asks for terminal-safe paste.
pub fn deliver(
    desktop: &dyn Desktop,
    text: &str,
    editable: Editable,
    settings: &Settings,
    terminal: bool,
) -> Result<Delivery, String> {
    if editable == Editable::No {
        desktop.copy(text)?;
        return Ok(Delivery::Copied);
    }
    desktop.insert(text, settings, terminal)?;
    Ok(Delivery::Pasted)
}
