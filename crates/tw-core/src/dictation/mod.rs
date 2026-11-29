//! Dictation state as the UI sees it (`dictation:state` event), plus the
//! state machine that drives it.

pub mod machine;

use serde::{Deserialize, Serialize};

use crate::text::AppInfo;

/// A press shorter than this does not paste (spec §2.1).
pub const MIN_HOLD_MS: u64 = 500;
/// Window for a second tap (double-tap → hands-free). Pressing again this soon
/// after hands-free started cancels instead of stopping.
pub const DOUBLE_TAP_MS: u64 = 500;
/// Pressing another app's shortcut within this window cancels silently.
pub const FOREIGN_SHORTCUT_WINDOW_MS: u64 = 1_000;
pub const SESSION_WARN_MS: u64 = 19 * 60 * 1_000;
pub const SESSION_LIMIT_MS: u64 = 20 * 60 * 1_000;

/// How long the language model may take on `words` words, for Polish and
/// Command Mode alike: 20 seconds, plus 10 seconds for every 100 words beyond
/// the first 100.
pub fn model_time_limit_ms(words: u32) -> u64 {
    20_000 + u64::from(words.saturating_sub(100)) * 100
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DictationPhase {
    #[default]
    Idle,
    Listening,
    Processing,
    Notice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DictationMode {
    /// Hold the shortcut, release to finish.
    #[default]
    Hold,
    /// Started by double-tap, the hands-free shortcut or a pill click.
    HandsFree,
    /// Command Mode: hold its shortcut and say what to change.
    Command,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProcessingStage {
    Transcribing,
    Polishing,
    /// The language model is carrying out a Command Mode instruction.
    Editing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeKind {
    Cancelled,
    PasteFailed,
    NoSpeech,
    NoMicrophone,
    StillProcessing,
    NoModel,
    TimeLimitWarning,
    /// Polish ran out of time, so the text from before it was pasted.
    PolishTimedOut,
    /// Command Mode ran out of time, so nothing was changed.
    CommandTimedOut,
    /// The Command Mode shortcut was pressed without a language model.
    CommandNeedsModel,
    /// The Landing notice: the text was pasted into `Notice::app`.
    Landed,
    /// No text field had focus, so the text was left on the clipboard.
    Copied,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeActionKind {
    /// Transcribe the cancelled audio and paste it.
    Undo,
    PasteLast,
    /// Put the last transcript on the clipboard.
    CopyLast,
    OpenSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeAction {
    pub kind: NoticeActionKind,
    pub label: String,
}

/// A small auto-dismissing card above the pill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
    pub action: Option<NoticeAction>,
    /// The app the text went to, for `Landed` and `Copied`.
    pub app: Option<AppInfo>,
}

/// Payload of `dictation:state` and result of `get_dictation_state`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationState {
    pub phase: DictationPhase,
    /// Set while listening or processing.
    pub mode: Option<DictationMode>,
    /// Set while processing.
    pub stage: Option<ProcessingStage>,
    /// Always set in the notice phase. Also set while listening (the
    /// 19-minute warning) and processing ("Still processing your last
    /// dictation"), shown above the pill without leaving that phase.
    pub notice: Option<Notice>,
    /// Time spent listening in this session: counting up while listening,
    /// frozen at the recorded length while processing, 0 otherwise.
    pub elapsed_ms: u64,
}

impl DictationState {
    pub fn idle() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_gets_20_seconds_plus_10_for_every_100_words_beyond_100() {
        let cases = [
            (0, 20_000),
            (100, 20_000),
            (101, 20_100),
            (150, 25_000),
            (200, 30_000),
            (1_100, 120_000),
        ];
        for (words, ms) in cases {
            assert_eq!(model_time_limit_ms(words), ms, "{words} words");
        }
    }

    #[test]
    fn idle_serialises_with_nulls() {
        let json = serde_json::to_value(DictationState::idle()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "phase": "idle",
                "mode": null,
                "stage": null,
                "notice": null,
                "elapsedMs": 0
            })
        );
    }
}
