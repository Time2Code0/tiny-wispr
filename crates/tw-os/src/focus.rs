//! The focused field: whether it takes text, and the text around its
//! cursor. macOS asks Accessibility, Windows UI Automation and Linux AT-SPI
//! (X11 only). It never prompts: without the permission, or where the app
//! doesn't report its fields, the answer is `FocusedField::unknown()`.

use tw_core::FocusedField;

use super::platform;

/// Blocks for at most about a quarter of a second per OS call, so call it
/// off the UI thread.
pub fn focused_field() -> FocusedField {
    platform::focus::focused_field()
}
