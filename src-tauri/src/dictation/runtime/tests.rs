//! The whole runtime driven by fakes: a scripted microphone, a fake
//! transcriber, a recording desktop and sink. Time is a fake clock; the
//! audio, pipeline and insertion threads are real.

use std::f32::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant as StdInstant};

use tw_core::dictation::machine::{Event, Instant, Problem, Sound};
use tw_core::dictation::{NoticeActionKind, NoticeKind};
use tw_core::history::{HistoryRetention, HistoryStore};
use tw_core::hotkey::HotkeyAction::{Cancel, CommandMode, HandsFree, PushToTalk};
use tw_core::instructions::InstructionLayers;
use tw_core::text::command::CommandRequest;
use tw_core::text::polish::PolishRequest;
use tw_core::text::{AppInfo, DictionaryEntry, Snippet};
use tw_core::{CursorContext, DictationPhase, DictationState, Editable, FocusedField, Settings};
use tw_models::Inventory;
use tw_stt::{Result as SttResult, SttError, TranscribeOptions, Transcriber, Transcript};

use super::*;
use crate::dictation::engine::WhisperModels;
use crate::dictation::{AudioSource, Desktop, NoPolish, Polisher, Sink, Transcribers};
use crate::events::HotkeyCapture;
use crate::state::{AppPaths, Data};
use crate::store::HistoryFile;
use crate::store::tests::temp_dir;

const WAIT: Duration = Duration::from_secs(10);

/// Half a second of near silence around a second of a loud tone, so the
/// speech detector finds speech.
fn speech() -> Vec<f32> {
    let quiet = |n: usize| (0..n).map(|i| if i % 2 == 0 { 0.001 } else { -0.001 });
    let tone = (0..16_000).map(|i| {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f32 / 16_000.0;
        (TAU * 220.0 * t).sin() * 0.4
    });
    quiet(8_000).chain(tone).chain(quiet(8_000)).collect()
}

struct FakeSource {
    samples: Vec<f32>,
    fail: Option<Problem>,
}

impl AudioSource for FakeSource {
    fn start(&mut self, _device: Option<&str>) -> Result<(), Problem> {
        self.fail.clone().map_or(Ok(()), Err)
    }

    fn stop(&mut self) -> tw_audio::Recording {
        tw_audio::Recording {
            samples: self.samples.clone(),
            ..tw_audio::Recording::default()
        }
    }

    fn cancel(&mut self) {}

    fn start_monitor(&mut self, _device: Option<&str>) -> tw_audio::Result<()> {
        match self.fail {
            Some(Problem::NoMicrophone) => Err(tw_audio::AudioError::NoDevice),
            _ => Ok(()),
        }
    }

    fn stop_monitor(&mut self) {}
}

/// Returns `text`. While `gate` is set, each call waits for one message on
/// it first and ignores cancellation, like a model that answers late.
struct FakeTranscriber {
    text: String,
    gate: Option<Mutex<Receiver<()>>>,
    /// Whisper's initial prompt for each transcription.
    prompts: Mutex<Vec<Option<String>>>,
}

impl Transcriber for FakeTranscriber {
    fn transcribe(
        &self,
        samples: &[f32],
        options: &TranscribeOptions,
        _cancel: &AtomicBool,
    ) -> SttResult<Transcript> {
        lock(&self.prompts).push(options.initial_prompt.clone());
        if let Some(gate) = &self.gate {
            lock(gate)
                .recv_timeout(WAIT)
                .map_err(|_| SttError::Cancelled)?;
        }
        Ok(Transcript {
            text: self.text.clone(),
            language: Some("en".into()),
            audio_ms: samples.len() as u64 / 16,
            processing_ms: 1,
        })
    }
}

struct FakeTranscribers {
    model: Option<Arc<FakeTranscriber>>,
}

impl Transcribers for FakeTranscribers {
    fn has_model(&self, _settings: &Settings) -> bool {
        self.model.is_some()
    }

    fn load(&self, _settings: &Settings) -> Result<Arc<dyn Transcriber>, Problem> {
        self.model
            .clone()
            .map(|m| m as Arc<dyn Transcriber>)
            .ok_or(Problem::NoModel)
    }
}

#[derive(Default)]
struct FakeDesktop {
    frontmost: Mutex<Option<AppInfo>>,
    focused: Mutex<FocusedField>,
    inserted: Mutex<Vec<String>>,
    /// Text put on the clipboard to stay there.
    copied: Mutex<Vec<String>>,
    /// What the copy shortcut would copy; each use is counted.
    selection_copy: Mutex<Option<String>>,
    selection_copies: Mutex<usize>,
    sounds: Mutex<Vec<Sound>>,
    fail_insert: AtomicBool,
    /// Whether each insertion was terminal-safe.
    into_terminal: Mutex<Vec<bool>>,
    /// The frontmost app's Project files.
    project: Mutex<Option<Vec<String>>>,
    skills: Mutex<Option<Vec<String>>>,
    /// Each skill lookup: whether it may use the Project, and the extra
    /// folders.
    skill_lookups: Mutex<Vec<(bool, Vec<String>)>>,
}

impl Desktop for FakeDesktop {
    fn frontmost_app(&self) -> Option<AppInfo> {
        lock(&self.frontmost).clone()
    }

    fn project_files(&self, _app: &AppInfo) -> Option<Arc<[String]>> {
        lock(&self.project).clone().map(Into::into)
    }

    fn skill_names(&self, app: Option<&AppInfo>, extra: &[String]) -> Option<Arc<[String]>> {
        lock(&self.skill_lookups).push((app.is_some(), extra.to_vec()));
        lock(&self.skills).clone().map(Into::into)
    }

    fn focused_field(&self) -> FocusedField {
        lock(&self.focused).clone()
    }

    fn insert(&self, text: &str, _settings: &Settings, terminal: bool) -> Result<(), String> {
        if self.fail_insert.load(Ordering::Relaxed) {
            return Err("nothing has focus".into());
        }
        lock(&self.inserted).push(text.to_owned());
        lock(&self.into_terminal).push(terminal);
        Ok(())
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        lock(&self.copied).push(text.to_owned());
        Ok(())
    }

    fn copy_selection(&self) -> Result<Option<String>, String> {
        *lock(&self.selection_copies) += 1;
        Ok(lock(&self.selection_copy).clone())
    }

    fn play(&self, sound: Sound) {
        lock(&self.sounds).push(sound);
    }

    fn microphone_denied(&self) -> bool {
        false
    }
}

type Answer = Box<dyn Fn(&PolishRequest) -> Option<String> + Send + Sync>;

/// A language model that records every request and answers from a script.
struct FakePolisher {
    requests: Mutex<Vec<PolishRequest>>,
    answer: Answer,
    commands: Mutex<Vec<CommandRequest>>,
    command_answer: Option<String>,
}

impl FakePolisher {
    fn new(answer: impl Fn(&PolishRequest) -> Option<String> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            answer: Box::new(answer),
            commands: Mutex::new(Vec::new()),
            command_answer: None,
        })
    }

    /// Answers every Command Mode request with `answer`.
    fn commands(answer: &str) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            answer: Box::new(|_| None),
            commands: Mutex::new(Vec::new()),
            command_answer: Some(answer.to_owned()),
        })
    }

    fn requests(&self) -> Vec<PolishRequest> {
        lock(&self.requests).clone()
    }

    fn command_requests(&self) -> Vec<CommandRequest> {
        lock(&self.commands).clone()
    }
}

impl Polisher for FakePolisher {
    fn active(&self, _settings: &Settings) -> bool {
        true
    }

    fn polish(&self, request: &PolishRequest, _stop: &AtomicBool) -> Option<String> {
        lock(&self.requests).push(request.clone());
        (self.answer)(request)
    }

    fn command(&self, request: &CommandRequest, _stop: &AtomicBool) -> Option<String> {
        lock(&self.commands).push(request.clone());
        self.command_answer.clone()
    }
}

/// A language model whose request only starts once the test opens `gate`,
/// like one still loading when the user presses Esc. It records whether the
/// job's stop flag was set by then.
struct GatedPolisher {
    gate: Mutex<Receiver<()>>,
    saw_stop: Mutex<Option<bool>>,
}

impl GatedPolisher {
    fn new() -> (std::sync::mpsc::Sender<()>, Arc<Self>) {
        let (open, gate) = channel();
        let model = Arc::new(Self {
            gate: Mutex::new(gate),
            saw_stop: Mutex::new(None),
        });
        (open, model)
    }

    fn start(&self, stop: &AtomicBool) -> Option<String> {
        lock(&self.gate).recv_timeout(WAIT).ok()?;
        let stopped = stop.load(Ordering::SeqCst);
        *lock(&self.saw_stop) = Some(stopped);
        (!stopped).then(|| "Ran to the end.".to_owned())
    }
}

impl Polisher for GatedPolisher {
    fn active(&self, _settings: &Settings) -> bool {
        true
    }

    fn polish(&self, _request: &PolishRequest, stop: &AtomicBool) -> Option<String> {
        self.start(stop)
    }

    fn command(&self, _request: &CommandRequest, stop: &AtomicBool) -> Option<String> {
        self.start(stop)
    }
}

/// A language model that only answers once told to stop, and then with
/// `late`: like one whose answer arrives just as Polish is skipped.
struct SlowPolisher {
    requests: Mutex<usize>,
    cancelled: Mutex<bool>,
    wake: Condvar,
    late: Option<String>,
}

impl SlowPolisher {
    fn new(late: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(0),
            cancelled: Mutex::new(false),
            wake: Condvar::new(),
            late: late.map(str::to_owned),
        })
    }

    fn requests(&self) -> usize {
        *lock(&self.requests)
    }

    fn wait_for_cancel(&self) -> Option<String> {
        let cancelled = lock(&self.cancelled);
        let _cancelled = self
            .wake
            .wait_timeout_while(cancelled, WAIT, |cancelled| !*cancelled)
            .unwrap();
        self.late.clone()
    }
}

impl Polisher for SlowPolisher {
    fn active(&self, _settings: &Settings) -> bool {
        true
    }

    fn polish(&self, _request: &PolishRequest, _stop: &AtomicBool) -> Option<String> {
        *lock(&self.requests) += 1;
        self.wait_for_cancel()
    }

    fn command(&self, _request: &CommandRequest, _stop: &AtomicBool) -> Option<String> {
        *lock(&self.requests) += 1;
        self.wait_for_cancel()
    }

    fn cancel(&self) {
        *lock(&self.cancelled) = true;
        self.wake.notify_all();
    }
}

#[derive(Default)]
struct FakeSink {
    states: Mutex<Vec<DictationState>>,
    history: Mutex<usize>,
    settings_opened: Mutex<usize>,
}

impl Sink for FakeSink {
    fn state(&self, state: &DictationState) {
        lock(&self.states).push(state.clone());
    }

    fn level(&self, _level: f32) {}

    fn history_changed(&self) {
        *lock(&self.history) += 1;
    }

    fn hotkey_captured(&self, _capture: HotkeyCapture) {}

    fn open_settings(&self) {
        *lock(&self.settings_opened) += 1;
    }
}

struct Setup {
    samples: Vec<f32>,
    mic_fails: Option<Problem>,
    transcribers: Option<Arc<dyn Transcribers>>,
    text: &'static str,
    gate: Option<Receiver<()>>,
    fail_insert: bool,
    polisher: Option<Arc<dyn Polisher>>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            samples: speech(),
            mic_fails: None,
            transcribers: None,
            text: " Hello world.",
            gate: None,
            fail_insert: false,
            polisher: None,
        }
    }
}

struct Harness {
    runtime: Runtime,
    rx: Receiver<Msg>,
    now: Instant,
    desktop: Arc<FakeDesktop>,
    sink: Arc<FakeSink>,
    data: Arc<Data>,
    dir: PathBuf,
}

impl Harness {
    fn new(setup: Setup) -> Self {
        let dir = temp_dir("runtime");
        let data = Arc::new(Data::load(AppPaths::new(&dir)));
        let desktop = Arc::new(FakeDesktop {
            fail_insert: AtomicBool::new(setup.fail_insert),
            ..FakeDesktop::default()
        });
        let sink = Arc::new(FakeSink::default());
        let transcribers = setup.transcribers.unwrap_or_else(|| {
            Arc::new(FakeTranscribers {
                model: Some(Arc::new(FakeTranscriber {
                    text: setup.text.into(),
                    gate: setup.gate.map(Mutex::new),
                    prompts: Mutex::default(),
                })),
            })
        });
        let deps = Deps {
            data: Arc::clone(&data),
            transcribers,
            desktop: Arc::clone(&desktop) as Arc<dyn Desktop>,
            polisher: setup.polisher.unwrap_or_else(|| Arc::new(NoPolish)),
            sink: Arc::clone(&sink) as Arc<dyn Sink>,
            keys: Arc::new(Keys::default()),
        };
        let (tx, rx) = channel();
        let source = Box::new(FakeSource {
            samples: setup.samples,
            fail: setup.mic_fails,
        });
        Self {
            runtime: Runtime::new(deps, source, tx, Arc::new(Shared::default())),
            rx,
            now: 1_000,
            desktop,
            sink,
            data,
            dir,
        }
    }

    fn send(&mut self, event: Event) {
        self.runtime.handle(Msg::Event(event), self.now);
    }

    fn advance(&mut self, ms: u64) {
        self.now += ms;
        self.runtime.fire_due(self.now);
    }

    fn view(&self) -> DictationState {
        lock(&self.runtime.shared.view).clone()
    }

    fn phase(&self) -> DictationPhase {
        self.view().phase
    }

    /// Feeds what the worker threads send back until `done` holds.
    fn pump_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = StdInstant::now() + WAIT;
        while !done(self) {
            assert!(StdInstant::now() < deadline, "timed out waiting for {what}");
            if let Ok(msg) = self.rx.recv_timeout(Duration::from_millis(20)) {
                self.runtime.handle(msg, self.now);
            }
        }
    }

    fn inserted(&self) -> Vec<String> {
        lock(&self.desktop.inserted).clone()
    }

    fn copied(&self) -> Vec<String> {
        lock(&self.desktop.copied).clone()
    }

    fn notice(&self) -> Option<NoticeKind> {
        self.view().notice.map(|n| n.kind)
    }

    /// One dictation of the transcript, returning what was pasted.
    /// The text this dictation inserted.
    fn dictate(&mut self) -> String {
        let before = self.inserted().len();
        self.hold_and_release();
        self.pump_until("insertion", |h| h.inserted().len() > before);
        self.inserted()[before..].join("")
    }

    /// Feeds messages until the audio thread reports the microphone open.
    fn listening(&mut self) {
        loop {
            let msg = self
                .rx
                .recv_timeout(WAIT)
                .expect("timed out waiting for the microphone");
            let started = matches!(msg, Msg::Event(Event::CaptureStarted { .. }));
            self.runtime.handle(msg, self.now);
            if started {
                break;
            }
        }
        assert_eq!(self.phase(), DictationPhase::Listening);
    }

    /// Push to talk held long enough to count as a hold.
    fn hold_and_release(&mut self) {
        self.send(Event::HotkeyPressed(PushToTalk));
        self.listening();
        self.advance(1_200);
        self.send(Event::HotkeyReleased(PushToTalk));
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn hold_and_release_inserts_the_transcript_and_records_history() {
    let mut h = Harness::new(Setup::default());
    h.hold_and_release();
    assert_eq!(h.phase(), DictationPhase::Processing);
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    h.pump_until("idle", |h| h.phase() == DictationPhase::Idle);

    assert_eq!(h.inserted(), vec!["Hello world."]);
    let history = h.data.history.get().entries().to_vec();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].raw_text, "Hello world.");
    assert_eq!(history[0].word_count, 2);
    assert_eq!(*lock(&h.sink.history), 1);
    assert_eq!(
        lock(&h.runtime.shared.last_text).as_deref(),
        Some("Hello world.")
    );
    assert_eq!(*lock(&h.desktop.sounds), vec![Sound::Start, Sound::Stop]);
    let phases: Vec<_> = lock(&h.sink.states).iter().map(|s| s.phase).collect();
    assert_eq!(
        phases,
        vec![
            DictationPhase::Listening,
            DictationPhase::Processing,
            DictationPhase::Idle
        ]
    );
}

#[test]
fn the_frontmost_apps_group_style_reaches_the_pasted_text() {
    use tw_core::WritingStyle::{Casual, Excited, VeryCasual};
    use tw_core::groups::{EMAIL_ID, OTHER_GROUP_ID, WORK_MESSAGES_ID};
    let app = |name: &str, id: &str| AppInfo {
        name: name.into(),
        id: Some(id.into()),
    };
    let cases = [
        // Casual drops the final period only in a Messages group.
        (
            Some(app("Slack", "com.tinyspeck.slackmacgap")),
            "Hello world",
        ),
        (Some(app("Mail", "com.apple.mail")), "Hello world!"),
        // Developer tools: no capital at the start, no final period.
        (Some(app("Ghostty", "com.mitchellh.ghostty")), "hello world"),
        (Some(app("Notes", "com.apple.Notes")), "hello world"),
        (None, "hello world"),
    ];
    for (frontmost, expected) in cases {
        let mut h = Harness::new(Setup::default());
        h.data
            .settings
            .update(|s| {
                let groups = &mut s.app_groups;
                groups.update(WORK_MESSAGES_ID, style(Casual)).unwrap();
                groups.update(EMAIL_ID, style(Excited)).unwrap();
                groups.update(OTHER_GROUP_ID, style(VeryCasual)).unwrap();
            })
            .unwrap();
        *lock(&h.desktop.frontmost) = frontmost.clone();
        h.hold_and_release();
        h.pump_until("insertion", |h| !h.inserted().is_empty());
        assert_eq!(h.inserted(), vec![expected], "{frontmost:?}");
    }
}

#[test]
fn a_paste_into_a_terminal_is_terminal_safe() {
    let cases = [
        ("Ghostty", "com.mitchellh.ghostty", true),
        ("Terminal", "com.apple.Terminal", true),
        // Every app in a Developer group, as well.
        ("Cursor", "com.todesktop.230313mzl4w4u92", true),
        ("Notes", "com.apple.Notes", true),
        ("TextEdit", "com.apple.TextEdit", false),
    ];
    for (name, id, terminal) in cases {
        let mut h = Harness::new(Setup::default());
        h.data
            .settings
            .update(|s| {
                let groups = &mut s.app_groups;
                let mine = groups
                    .create_group(
                        "Scripts",
                        tw_core::GroupType::Developer,
                        tw_core::WritingStyle::Formal,
                    )
                    .unwrap();
                let notes = tw_core::groups::AppRef {
                    id: "com.apple.Notes".into(),
                    name: "Notes".into(),
                };
                groups.place_app(&notes, &mine).unwrap();
            })
            .unwrap();
        *lock(&h.desktop.frontmost) = Some(AppInfo {
            name: name.into(),
            id: Some(id.into()),
        });
        h.hold_and_release();
        h.pump_until("insertion", |h| !h.inserted().is_empty());
        assert_eq!(*lock(&h.desktop.into_terminal), vec![terminal], "{name}");
    }
}

fn style(style: tw_core::WritingStyle) -> tw_core::groups::AppGroupUpdate {
    tw_core::groups::AppGroupUpdate {
        style: Some(style),
        ..tw_core::groups::AppGroupUpdate::default()
    }
}

fn word(word: &str, misspelling: Option<&str>) -> DictionaryEntry {
    DictionaryEntry {
        id: word.into(),
        word: word.into(),
        misspelling: misspelling.map(Into::into),
        created_at: 1,
    }
}

fn snippet(trigger: &str, expansion: &str) -> Snippet {
    Snippet {
        id: trigger.into(),
        trigger: trigger.into(),
        expansion: expansion.into(),
        created_at: 1,
    }
}

/// A dictation into Other, set to very casual so the Style rules are easy to
/// tell from the model's answer.
fn very_casual(text: &'static str, polisher: Arc<dyn Polisher>) -> Harness {
    let h = Harness::new(Setup {
        text,
        polisher: Some(polisher),
        ..Setup::default()
    });
    h.data
        .settings
        .update(|s| {
            s.app_groups
                .update(
                    tw_core::groups::OTHER_GROUP_ID,
                    style(tw_core::WritingStyle::VeryCasual),
                )
                .unwrap();
        })
        .unwrap();
    h
}

#[test]
fn with_a_model_the_answer_is_pasted_and_no_style_rule_runs_after_it() {
    use tw_core::groups::GroupType;
    let model = FakePolisher::new(|_| Some("Okay, we ship it on Friday.".into()));
    let mut h = very_casual(" So we ship it on Friday.", model.clone());
    assert_eq!(h.dictate(), "Okay, we ship it on Friday.");
    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].text, "So we ship it on Friday.");
    assert_eq!(requests[0].style, tw_core::WritingStyle::VeryCasual);
    assert_eq!(requests[0].group_type, GroupType::Writing);
}

/// Every file under `dir`, read as text.
fn files_text(dir: &Path) -> String {
    let mut text = String::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            text.push_str(&files_text(&path));
        } else {
            text.push_str(&String::from_utf8_lossy(
                &fs::read(&path).unwrap_or_default(),
            ));
        }
    }
    text
}

#[test]
fn the_text_around_the_cursor_reaches_the_model_and_is_kept_nowhere() {
    let model = FakePolisher::new(|_| Some("Send it to Shivaani tomorrow.".into()));
    let mut h = very_casual(" Send it to shivani tomorrow.", model.clone());
    let long_selection = format!("Dear Shivaani,{}", " x".repeat(400));
    *lock(&h.desktop.focused) = FocusedField {
        editable: Editable::Yes,
        around: Some(CursorContext::new(
            "Thanks, Shivaani. ",
            &long_selection,
            " Best",
        )),
    };
    assert_eq!(h.dictate(), "Send it to Shivaani tomorrow.");
    h.pump_until("idle", |h| h.phase() == DictationPhase::Idle);

    let context = model.requests()[0].cursor_context.clone().expect("context");
    assert_eq!(context.before, "Thanks, Shivaani. ");
    assert_eq!(context.after, " Best");
    assert!(context.selection.starts_with("Dear Shivaani,"));
    assert_eq!(
        context.selection.chars().count(),
        tw_core::focus::CONTEXT_CHARS
    );
    assert!(!files_text(&h.dir).contains("Shivaani."));
}

#[test]
fn without_the_text_around_the_cursor_the_model_gets_no_context() {
    for field in [
        FocusedField::unknown(),
        FocusedField {
            editable: Editable::Yes,
            around: Some(CursorContext::default()),
        },
    ] {
        let model = FakePolisher::new(|r| Some(r.text.clone()));
        let mut h = very_casual(" Send it to shivani tomorrow.", model.clone());
        *lock(&h.desktop.focused) = field;
        h.dictate();
        assert_eq!(model.requests()[0].cursor_context, None);
    }
}

#[test]
fn your_instructions_reach_the_model_and_edits_apply_to_the_next_dictation() {
    let model = FakePolisher::new(|_| Some("We ship it on Friday.".into()));
    let mut h = very_casual(" So we ship it on Friday.", model.clone());
    let file = h.data.paths.instructions_dir.join("user.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "British spelling.").unwrap();
    h.dictate();
    fs::write(&file, "Never use em dashes.").unwrap();
    h.dictate();
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].instructions.user, "British spelling.");
    assert_eq!(requests[1].instructions.user, "Never use em dashes.");
}

fn instructions_file(h: &Harness, name: &str, text: &str) {
    let file = h.data.paths.instructions_dir.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, text).unwrap();
}

#[test]
fn the_apps_group_and_its_own_instructions_reach_the_model_in_order() {
    let model = FakePolisher::new(|_| Some("We ship it on Friday.".into()));
    let mut h = very_casual(" So we ship it on Friday.", model.clone());
    instructions_file(&h, "user.md", "British spelling.");
    instructions_file(&h, "groups/email.md", "Keep it short.");
    instructions_file(&h, "groups/work-messages.md", "No greetings.");
    instructions_file(&h, "apps/com.apple.mail.md", "Sign off with Cheers.");
    let mail = AppInfo {
        name: "Mail".into(),
        id: Some("com.apple.mail".into()),
    };
    let outlook = AppInfo {
        name: "Outlook".into(),
        id: Some("com.microsoft.Outlook".into()),
    };

    *lock(&h.desktop.frontmost) = Some(mail.clone());
    h.dictate();
    *lock(&h.desktop.frontmost) = Some(outlook);
    h.dictate();
    h.data
        .settings
        .update(|s| {
            s.app_groups
                .place_app(
                    &tw_core::groups::AppRef {
                        id: "com.apple.mail".into(),
                        name: "Mail".into(),
                    },
                    tw_core::groups::WORK_MESSAGES_ID,
                )
                .unwrap();
        })
        .unwrap();
    *lock(&h.desktop.frontmost) = Some(mail);
    h.dictate();
    *lock(&h.desktop.frontmost) = None;
    h.dictate();

    let layers: Vec<_> = model
        .requests()
        .into_iter()
        .map(|r| r.instructions)
        .collect();
    let expected = |group: &str, app: &str| InstructionLayers {
        user: "British spelling.".into(),
        group: group.into(),
        app: app.into(),
    };
    assert_eq!(
        layers,
        vec![
            expected("Keep it short.", "Sign off with Cheers."),
            expected("Keep it short.", ""),
            expected("No greetings.", "Sign off with Cheers."),
            expected("", ""),
        ]
    );
}

#[test]
fn at_cleanup_level_none_no_instructions_reach_a_model() {
    let model = FakePolisher::new(|_| Some("Wrong.".into()));
    let mut h = very_casual(" So we ship it on Friday.", model.clone());
    let file = h.data.paths.instructions_dir.join("user.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "Reply in capitals.").unwrap();
    h.data
        .settings
        .update(|s| s.cleanup_level = tw_core::CleanupLevel::None)
        .unwrap();
    assert_eq!(h.dictate(), "So we ship it on Friday.");
    assert!(model.requests().is_empty());
}

#[test]
fn a_rejected_answer_pastes_the_text_before_polish_with_the_style_rules() {
    let model = FakePolisher::new(|_| None);
    let mut h = very_casual(" Um, so we ship it on Friday.", model.clone());
    assert_eq!(h.dictate(), "so we ship it on Friday");
    assert_eq!(model.requests().len(), 1);
}

#[test]
fn snippet_expansions_reach_the_model_as_placeholders_and_come_back_exactly() {
    let model = FakePolisher::new(|r| Some(format!("Book a time here: {}.", r.placeholders[0])));
    let mut h = very_casual(" Book a time here, calendar link.", model.clone());
    h.data
        .snippets
        .update(|s| s.push(snippet("calendar link", "https://cal.example.com/Amelia")))
        .unwrap();
    assert_eq!(
        h.dictate(),
        "Book a time here: https://cal.example.com/Amelia."
    );
    let request = &model.requests()[0];
    assert_eq!(request.placeholders.len(), 1);
    assert!(
        request.text.contains(&request.placeholders[0]),
        "{request:?}"
    );
    assert!(!request.text.contains("cal.example.com"), "{request:?}");
}

#[test]
fn a_lost_placeholder_pastes_the_text_before_polish_with_the_style_rules() {
    let model = FakePolisher::new(|r| Some(r.text.replace(&r.placeholders[0], "my calendar")));
    let mut h = very_casual(" Book a time here, calendar link.", model.clone());
    h.data
        .snippets
        .update(|s| s.push(snippet("calendar link", "https://cal.example.com/Amelia")))
        .unwrap();
    assert_eq!(
        h.dictate(),
        "book a time here, https://cal.example.com/Amelia"
    );
}

#[test]
fn a_dictation_that_is_only_a_snippet_trigger_skips_the_model() {
    let model = FakePolisher::new(|_| Some("Wrong.".into()));
    let mut h = very_casual(" Calendar link.", model.clone());
    h.data
        .snippets
        .update(|s| s.push(snippet("calendar link", "https://cal.example.com/Amelia")))
        .unwrap();
    assert_eq!(h.dictate(), "https://cal.example.com/Amelia");
    assert!(model.requests().is_empty());
}

#[test]
fn one_and_two_word_dictations_skip_the_model() {
    let model = FakePolisher::new(|_| Some("Wrong.".into()));
    let mut h = very_casual(" Thanks, Anna.", model.clone());
    assert_eq!(h.dictate(), "thanks, Anna");
    assert!(model.requests().is_empty());
}

#[test]
fn dictionary_corrections_run_before_and_after_the_model() {
    let model = FakePolisher::new(|r| Some(r.text.replace("Wispr", "Whisper")));
    let mut h = very_casual(" I use tiny whisper every day.", model.clone());
    h.data
        .dictionary
        .update(|d| d.push(word("Tiny Wispr", Some("tiny whisper"))))
        .unwrap();
    assert_eq!(h.dictate(), "I use Tiny Wispr every day.");
    assert_eq!(model.requests()[0].text, "I use Tiny Wispr every day.");
}

#[test]
fn long_dictations_are_polished_part_by_part() {
    let sentence =
        "The garden project is on schedule and the new benches arrive on Tuesday morning. ";
    let text: &'static str = String::leak(format!(" {}", sentence.repeat(50)));
    // Every second part is rejected and falls back on its own.
    let calls = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&calls);
    let model = FakePolisher::new(move |r| {
        let mut n = lock(&counter);
        *n += 1;
        (*n % 2 == 1).then(|| r.text.to_uppercase())
    });
    let mut h = very_casual(text, model.clone());
    let pasted = h.dictate();
    let requests = model.requests();
    assert!(requests.len() >= 10, "{} parts", requests.len());
    let parts: Vec<&str> = pasted.split("\n\n").collect();
    assert_eq!(parts.len(), requests.len());
    assert!(parts[0].starts_with("THE GARDEN PROJECT"), "{:?}", parts[0]);
    assert!(parts[1].starts_with("the garden project"), "{:?}", parts[1]);
    assert_eq!(*lock(&calls), requests.len());
}

fn polishing(h: &mut Harness) {
    h.hold_and_release();
    h.pump_until("polishing", |h| {
        h.view().stage == Some(tw_core::dictation::ProcessingStage::Polishing)
    });
}

#[test]
fn polish_that_runs_out_of_time_pastes_the_text_from_before_it_with_a_notice() {
    // 18 sentences of 14 words: 252 words, so 20 s + 15.2 s.
    let sentence =
        "Um, the garden project is on schedule and the benches arrive on Tuesday morning. ";
    let text: &'static str = String::leak(format!(" {}", sentence.repeat(18)));
    let model = SlowPolisher::new(Some("Too late."));
    let mut h = very_casual(text, model.clone());
    polishing(&mut h);
    h.pump_until("the model to get the first part", |_| model.requests() > 0);
    h.advance(35_199);
    assert_eq!(h.phase(), DictationPhase::Processing);
    assert!(h.inserted().is_empty());

    h.advance(1);
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    let pasted = h.inserted().join("");
    assert!(
        pasted.starts_with("the garden project is on schedule"),
        "{pasted}"
    );
    assert!(!pasted.contains("Too late"), "{pasted}");
    assert_eq!(model.requests(), 1, "no part is sent after the time limit");
    assert_eq!(h.notice(), Some(NoticeKind::PolishTimedOut));
}

#[test]
fn esc_while_polishing_pastes_the_text_from_before_polish_and_ignores_the_late_answer() {
    let model = SlowPolisher::new(Some("Too late."));
    let mut h = very_casual(" Um, so we ship it on Friday.", model.clone());
    polishing(&mut h);
    h.send(Event::HotkeyPressed(Cancel));
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(h.inserted(), vec!["so we ship it on Friday"]);
    assert_eq!(h.notice(), None);
    assert_eq!(h.data.history.get().entries().len(), 1);
}

#[test]
fn history_off_keeps_nothing_but_counts_stats_and_clearing_keeps_them() {
    let mut h = Harness::new(Setup {
        text: " Um, hello world.",
        ..Setup::default()
    });
    h.hold_and_release();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    h.pump_until("history", |h| *lock(&h.sink.history) == 1);
    h.data.change_history(HistoryStore::clear).unwrap();
    let stats = h.data.history.get().stats(now_ms());
    assert_eq!((stats.total_dictations, stats.total_words), (1, 2));
    assert_eq!(stats.fixes_made, 1, "the filler counts as a fix");

    h.data
        .settings
        .update(|s| s.history_retention = HistoryRetention::Never)
        .unwrap();
    h.pump_until("idle", |h| h.phase() == DictationPhase::Idle);
    h.hold_and_release();
    h.pump_until("history", |h| *lock(&h.sink.history) == 2);

    let reloaded = HistoryFile::load(h.data.paths.history_file.clone()).get();
    assert!(reloaded.entries().is_empty(), "history off stores nothing");
    let stats = reloaded.stats(now_ms());
    assert_eq!((stats.total_dictations, stats.total_words), (2, 4));
}

#[test]
fn the_microphone_test_reports_whether_it_opened() {
    let mut h = Harness::new(Setup::default());
    let (reply, opened) = channel();
    h.runtime.handle(Msg::MicTest(Some(reply)), h.now);
    assert!(opened.recv_timeout(WAIT).unwrap().is_ok());

    let mut h = Harness::new(Setup {
        mic_fails: Some(Problem::NoMicrophone),
        ..Setup::default()
    });
    let (reply, opened) = channel();
    h.runtime.handle(Msg::MicTest(Some(reply)), h.now);
    let err = opened.recv_timeout(WAIT).unwrap().unwrap_err();
    assert_eq!(
        crate::error::CommandError::from(err).kind,
        crate::error::ErrorKind::NoMicrophone
    );
}

#[test]
fn sounds_follow_the_setting() {
    let mut h = Harness::new(Setup::default());
    h.data.settings.update(|s| s.sounds = false).unwrap();
    h.hold_and_release();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert!(lock(&h.desktop.sounds).is_empty());
}

#[test]
fn double_tap_starts_hands_free_until_the_next_press() {
    let mut h = Harness::new(Setup::default());
    h.send(Event::HotkeyPressed(PushToTalk));
    h.listening();
    h.advance(150);
    h.send(Event::HotkeyReleased(PushToTalk));
    h.advance(150);
    h.send(Event::HotkeyPressed(PushToTalk));
    h.send(Event::HotkeyReleased(PushToTalk));
    // Long past the double-tap window: still listening, hands-free.
    h.advance(5_000);
    assert_eq!(h.phase(), DictationPhase::Listening);
    assert_eq!(
        h.view().mode,
        Some(tw_core::DictationMode::HandsFree),
        "a double tap locks dictation on"
    );
    assert!(h.inserted().is_empty());

    h.send(Event::HotkeyPressed(HandsFree));
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(h.inserted(), vec!["Hello world."]);
}

#[test]
fn the_voice_model_is_held_for_as_long_as_capture_runs() {
    let model = Arc::new(FakeTranscriber {
        text: "Hello.".into(),
        gate: None,
        prompts: Mutex::default(),
    });
    let mut h = Harness::new(Setup {
        transcribers: Some(Arc::new(FakeTranscribers {
            model: Some(Arc::clone(&model)),
        })),
        ..Setup::default()
    });
    let idle = Arc::strong_count(&model);
    h.send(Event::StartRequested);
    h.listening();
    let deadline = StdInstant::now() + WAIT;
    while Arc::strong_count(&model) == idle {
        assert!(
            StdInstant::now() < deadline,
            "not loaded when capture starts"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    h.advance(60_000);
    assert_eq!(Arc::strong_count(&model), idle + 1);

    h.send(Event::HotkeyPressed(Cancel));
    let deadline = StdInstant::now() + WAIT;
    while Arc::strong_count(&model) > idle {
        assert!(StdInstant::now() < deadline, "the hold was never released");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_single_short_tap_is_dropped_silently() {
    let mut h = Harness::new(Setup::default());
    h.send(Event::HotkeyPressed(PushToTalk));
    h.listening();
    h.advance(150);
    h.send(Event::HotkeyReleased(PushToTalk));
    h.advance(1_000);
    assert_eq!(h.phase(), DictationPhase::Idle);
    assert_eq!(h.notice(), None);
    std::thread::sleep(Duration::from_millis(100));
    while let Ok(msg) = h.rx.try_recv() {
        h.runtime.handle(msg, h.now);
    }
    assert!(h.inserted().is_empty());
    assert!(h.data.history.get().entries().is_empty());
}

#[test]
fn cancel_while_listening_then_undo_inserts_the_kept_audio() {
    let mut h = Harness::new(Setup::default());
    h.send(Event::StartRequested);
    h.listening();
    h.advance(2_000);
    h.send(Event::HotkeyPressed(Cancel));
    assert_eq!(h.notice(), Some(NoticeKind::Cancelled));
    let action = h.view().notice.and_then(|n| n.action).map(|a| a.kind);
    assert_eq!(action, Some(NoticeActionKind::Undo));
    // The cancelled audio arrives from the audio thread and is kept.
    h.pump_until("kept audio", |h| !h.runtime.kept.is_empty());
    assert!(h.inserted().is_empty());

    h.send(Event::UndoRequested);
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(h.inserted(), vec!["Hello world."]);
    assert!(h.runtime.kept.is_empty());
}

#[test]
fn undo_right_after_cancel_waits_for_the_audio() {
    let mut h = Harness::new(Setup::default());
    h.send(Event::StartRequested);
    h.listening();
    h.advance(2_000);
    h.send(Event::CancelRequested);
    // Undo before the audio thread has handed the samples over.
    h.send(Event::UndoRequested);
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(h.inserted(), vec!["Hello world."]);
}

#[test]
fn the_cancelled_notice_expiring_drops_the_kept_audio() {
    let mut h = Harness::new(Setup::default());
    h.send(Event::StartRequested);
    h.listening();
    h.advance(2_000);
    h.send(Event::CancelRequested);
    h.pump_until("kept audio", |h| !h.runtime.kept.is_empty());
    h.advance(10_000);
    assert_eq!(h.phase(), DictationPhase::Idle);
    assert!(h.runtime.kept.is_empty());
}

#[test]
fn silence_shows_no_speech_and_inserts_nothing() {
    let mut h = Harness::new(Setup {
        samples: vec![0.0; 32_000],
        ..Setup::default()
    });
    h.hold_and_release();
    h.pump_until("a notice", |h| h.notice().is_some());
    assert_eq!(h.notice(), Some(NoticeKind::NoSpeech));
    assert!(h.inserted().is_empty());
    assert!(h.data.history.get().entries().is_empty());
}

#[test]
fn no_model_shows_a_notice_that_opens_settings() {
    let mut h = Harness::new(Setup {
        transcribers: Some(Arc::new(FakeTranscribers { model: None })),
        ..Setup::default()
    });
    h.send(Event::HotkeyPressed(PushToTalk));
    assert_eq!(h.notice(), Some(NoticeKind::NoModel));
    assert_ne!(h.phase(), DictationPhase::Listening);
    let action = h.view().notice.and_then(|n| n.action).map(|a| a.kind);
    assert_eq!(action, Some(NoticeActionKind::OpenSettings));
    h.send(Event::OpenSettingsRequested);
    assert_eq!(*lock(&h.sink.settings_opened), 1);
}

#[test]
fn a_missing_microphone_shows_a_notice() {
    let mut h = Harness::new(Setup {
        mic_fails: Some(Problem::NoMicrophone),
        ..Setup::default()
    });
    h.send(Event::HotkeyPressed(PushToTalk));
    h.pump_until("a notice", |h| h.notice().is_some());
    assert_eq!(h.notice(), Some(NoticeKind::NoMicrophone));
}

#[test]
fn failed_insertion_offers_paste_last_which_retries() {
    let mut h = Harness::new(Setup {
        fail_insert: true,
        ..Setup::default()
    });
    h.hold_and_release();
    h.pump_until("a notice", |h| h.notice().is_some());
    assert_eq!(h.notice(), Some(NoticeKind::PasteFailed));
    // The text is kept in history and as the last transcript.
    assert_eq!(h.data.history.get().entries().len(), 1);
    assert_eq!(
        lock(&h.runtime.shared.last_text).as_deref(),
        Some("Hello world.")
    );
    let action = h.view().notice.and_then(|n| n.action).map(|a| a.kind);
    assert_eq!(action, Some(NoticeActionKind::CopyLast));

    h.desktop.fail_insert.store(false, Ordering::Relaxed);
    h.send(Event::PasteLastRequested);
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(h.inserted(), vec!["Hello world."]);
    assert_eq!(
        h.data.history.get().entries().len(),
        1,
        "a paste is not a new dictation"
    );
}

#[test]
fn a_late_result_after_cancel_is_not_inserted() {
    let (open, gate) = channel::<()>();
    let mut h = Harness::new(Setup {
        gate: Some(gate),
        ..Setup::default()
    });
    h.hold_and_release();
    h.pump_until("the pipeline", |h| !h.runtime.running.is_empty());
    h.send(Event::CancelRequested);
    assert_eq!(h.notice(), Some(NoticeKind::Cancelled));
    // The stale transcription finishes after the cancel.
    open.send(()).unwrap();
    h.pump_until("the stale job to end", |h| h.runtime.running.is_empty());
    std::thread::sleep(Duration::from_millis(100));
    while let Ok(msg) = h.rx.try_recv() {
        h.runtime.handle(msg, h.now);
    }
    assert!(h.inserted().is_empty());
    assert!(h.data.history.get().entries().is_empty());

    // Undo transcribes the kept audio under a new job.
    h.send(Event::UndoRequested);
    open.send(()).unwrap();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(h.inserted(), vec!["Hello world."]);
}

#[test]
fn shortcut_recorder_suspends_dictation() {
    let mut h = Harness::new(Setup::default());
    h.runtime.handle(Msg::HotkeyCapture(true), h.now);
    h.send(Event::HotkeyPressed(PushToTalk));
    assert_eq!(h.phase(), DictationPhase::Idle);
    h.runtime.handle(Msg::HotkeyCapture(false), h.now);
    h.send(Event::HotkeyPressed(PushToTalk));
    h.listening();
}

/// The real Whisper model on a `say` recording. Skipped unless
/// `TINY_WISPR_TEST_MODELS` holds `whisper/ggml-tiny.en.bin`.
#[test]
fn real_whisper_model_transcribes_a_recording() {
    let Some(models) = std::env::var_os("TINY_WISPR_TEST_MODELS").map(PathBuf::from) else {
        eprintln!("skipping: TINY_WISPR_TEST_MODELS is not set");
        return;
    };
    if !models.join("whisper/ggml-tiny.en.bin").is_file() {
        eprintln!("skipping: ggml-tiny.en.bin is missing");
        return;
    }
    let Some(samples) = fixture("The quick brown fox jumps over the lazy dog.") else {
        return;
    };
    let whisper = Arc::new(WhisperModels::new(Inventory::new(models)));
    let mut h = Harness::new(Setup {
        samples,
        transcribers: Some(Arc::clone(&whisper) as Arc<dyn Transcribers>),
        ..Setup::default()
    });
    h.data
        .settings
        .update(|s| s.stt_model = Some("tiny.en".into()))
        .unwrap();
    h.hold_and_release();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    let text = h.inserted().remove(0).to_lowercase();
    assert!(
        text.contains("quick brown fox") && text.contains("lazy dog"),
        "{text}"
    );
    drop(h);
    whisper.unload();
}

fn fixture(text: &str) -> Option<Vec<f32>> {
    let out = std::env::temp_dir().join("tiny-wispr-app-fox.wav");
    if !out.exists() {
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/make-speech-fixture.sh");
        let made = Command::new(script).arg(text).arg(&out).output().ok()?;
        if !made.status.success() {
            eprintln!(
                "skipping: could not make a speech fixture: {}",
                String::from_utf8_lossy(&made.stderr)
            );
            return None;
        }
    }
    Some(tw_audio::wav::read(&out).ok()?.samples)
}

fn developer_harness(
    text: &'static str,
    polisher: Option<Arc<dyn Polisher>>,
) -> (Harness, Arc<FakeTranscriber>) {
    let whisper = Arc::new(FakeTranscriber {
        text: text.into(),
        gate: None,
        prompts: Mutex::default(),
    });
    let h = Harness::new(Setup {
        transcribers: Some(Arc::new(FakeTranscribers {
            model: Some(Arc::clone(&whisper)),
        })),
        polisher,
        ..Setup::default()
    });
    *lock(&h.desktop.frontmost) = Some(AppInfo {
        name: "Ghostty".into(),
        id: Some("com.mitchellh.ghostty".into()),
    });
    *lock(&h.desktop.project) = Some(vec![
        "src/lib/ipc/ipcTypes.ts".into(),
        "src/index.ts".into(),
        "scripts/index.ts".into(),
    ]);
    (h, whisper)
}

#[test]
fn project_file_names_spell_spoken_file_names_in_developer_groups() {
    let (mut h, whisper) = developer_harness(" Fix ipc types dot ts and at index dot ts.", None);
    assert_eq!(h.dictate(), "fix ipcTypes.ts and @index.ts");
    let prompt = lock(&whisper.prompts)[0].clone().unwrap_or_default();
    assert!(prompt.contains("ipcTypes.ts"), "{prompt}");

    h.pump_until("idle", |h| h.phase() == DictationPhase::Idle);
    h.data
        .settings
        .update(|s| {
            let off = tw_core::groups::AppGroupUpdate {
                use_project_names: Some(false),
                ..Default::default()
            };
            s.app_groups
                .update(tw_core::groups::DEVELOPER_TOOLS_ID, off)
                .unwrap();
        })
        .unwrap();
    assert_eq!(h.dictate(), "fix ipc types.ts and @index.ts");
    assert_eq!(lock(&whisper.prompts)[1], None, "no names for Whisper");
}

#[test]
fn project_file_names_reach_the_model_as_names_to_keep() {
    let model = FakePolisher::new(|r| Some(r.text.clone()));
    let (mut h, _) = developer_harness(
        " Please fix the bug in ipc types dot ts now.",
        Some(model.clone()),
    );
    assert_eq!(h.dictate(), "please fix the bug in ipcTypes.ts now");
    let request = &model.requests()[0];
    assert!(request.vocabulary.contains(&"ipcTypes.ts".to_owned()));
    assert_eq!(request.text, "Please fix the bug in [[1]] now.");
}

#[test]
fn project_file_names_keep_the_whisper_prompt_short() {
    let (mut h, whisper) = developer_harness(" Fix it.", None);
    let long: Vec<String> = (0..20)
        .map(|i| format!("src/Module{i:02}_{}.ts", "x".repeat(40)))
        .collect();
    *lock(&h.desktop.project) = Some(long);
    h.dictate();
    let prompt = lock(&whisper.prompts)[0].clone().unwrap_or_default();
    assert!(prompt.contains("Module00"), "{prompt}");
    assert!(
        prompt.len() <= tw_core::text::WHISPER_PROMPT_BYTES,
        "{}",
        prompt.len()
    );
}

#[test]
fn apps_outside_developer_groups_get_no_project_names() {
    let (mut h, whisper) = developer_harness(" Fix ipc types dot ts.", None);
    *lock(&h.desktop.frontmost) = Some(AppInfo {
        name: "Notes".into(),
        id: Some("com.apple.Notes".into()),
    });
    assert_eq!(h.dictate(), "Fix ipc types dot ts.");
    assert_eq!(lock(&whisper.prompts)[0], None);
}

const SELECTED: &str = "I wanted to let you know that I won't be able to make it on Thursday.";

/// A Command Mode harness whose focused field has `SELECTED` selected.
fn command_mode(instruction: &'static str, polisher: Arc<dyn Polisher>) -> Harness {
    let h = Harness::new(Setup {
        text: instruction,
        polisher: Some(polisher),
        ..Setup::default()
    });
    *lock(&h.desktop.focused) = FocusedField {
        editable: Editable::Yes,
        around: Some(CursorContext::new("Hi Amelia, ", SELECTED, " Best")),
    };
    h
}

impl Harness {
    /// The Command Mode shortcut held long enough, then released.
    fn command(&mut self) {
        self.send(Event::HotkeyPressed(CommandMode));
        self.listening();
        self.advance(1_200);
        self.send(Event::HotkeyReleased(CommandMode));
    }

    fn editing(&mut self) {
        self.command();
        self.pump_until("editing", |h| {
            h.view().stage == Some(tw_core::dictation::ProcessingStage::Editing)
        });
    }

    /// Waits until no pipeline is left running.
    fn settle(&mut self) {
        self.pump_until("the pipeline to end", |h| h.runtime.running.is_empty());
    }
}

#[test]
fn command_mode_gets_the_frontmost_apps_group_and_app_instructions() {
    let model = FakePolisher::commands("Sorry, I can't make Thursday.");
    let mut h = command_mode(" Make this shorter.", model.clone());
    instructions_file(&h, "groups/email.md", "Keep it short.");
    instructions_file(&h, "apps/com.microsoft.outlook.md", "Sign off with Cheers.");
    *lock(&h.desktop.frontmost) = Some(AppInfo {
        name: "Microsoft Outlook".into(),
        id: Some("com.microsoft.Outlook".into()),
    });
    h.command();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    let requests = model.command_requests();
    assert_eq!(requests[0].instructions.group, "Keep it short.");
    assert_eq!(requests[0].instructions.app, "Sign off with Cheers.");
}

#[test]
fn command_mode_replaces_the_selection_with_the_models_answer() {
    let model = FakePolisher::commands("Sorry, I can't make Thursday.");
    let mut h = command_mode(" Make this shorter.", model.clone());
    h.data
        .dictionary
        .update(|words| words.push(word("Amelia", None)))
        .unwrap();
    let file = h.data.paths.instructions_dir.join("user.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "British spelling.").unwrap();

    h.command();
    assert_eq!(h.view().mode, Some(tw_core::DictationMode::Command));
    h.pump_until("the Landing notice", |h| {
        h.notice() == Some(NoticeKind::Landed)
    });

    assert_eq!(h.inserted(), vec!["Sorry, I can't make Thursday."]);
    let requests = model.command_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].instruction, "Make this shorter.");
    assert_eq!(requests[0].selection, SELECTED);
    assert_eq!(requests[0].vocabulary, vec!["Amelia"]);
    assert_eq!(requests[0].instructions.user, "British spelling.");
    assert!(model.requests().is_empty(), "no Polish");
    assert!(
        h.data.history.get().entries().is_empty(),
        "no history entry"
    );
    assert_eq!(
        lock(&h.runtime.shared.last_text).as_deref(),
        Some("Sorry, I can't make Thursday.")
    );
}

#[test]
fn the_frontmost_apps_group_style_reaches_the_command() {
    let model = FakePolisher::commands("Done.");
    let mut h = command_mode(" Make this more formal.", model.clone());
    *lock(&h.desktop.frontmost) = Some(AppInfo {
        id: Some("com.apple.mail".into()),
        name: "Mail".into(),
    });
    h.command();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(
        model.command_requests()[0].group_type,
        tw_core::GroupType::Email
    );
}

#[test]
fn esc_while_editing_leaves_the_selection_unchanged() {
    let model = SlowPolisher::new(Some("Too late."));
    let mut h = command_mode(" Make this shorter.", model.clone());
    h.editing();
    h.send(Event::HotkeyPressed(Cancel));
    assert_eq!(h.notice(), Some(NoticeKind::Cancelled));
    h.settle();
    assert!(h.inserted().is_empty());
    assert_eq!(h.notice(), Some(NoticeKind::Cancelled));
    assert!(h.runtime.kept.is_empty(), "nothing kept for Undo");
}

#[test]
fn esc_before_the_model_starts_still_stops_the_command() {
    let (open, model) = GatedPolisher::new();
    let mut h = command_mode(" Make this shorter.", model.clone());
    h.editing();
    h.send(Event::HotkeyPressed(Cancel));
    open.send(()).unwrap();
    h.pump_until("the model to start", |_| lock(&model.saw_stop).is_some());
    assert_eq!(*lock(&model.saw_stop), Some(true));
    assert!(h.inserted().is_empty());
}

#[test]
fn esc_before_the_model_starts_still_skips_polish() {
    let (open, model) = GatedPolisher::new();
    let mut h = very_casual(" Um, so we ship it on Friday.", model.clone());
    polishing(&mut h);
    h.send(Event::HotkeyPressed(Cancel));
    open.send(()).unwrap();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(*lock(&model.saw_stop), Some(true));
    assert_eq!(h.inserted(), vec!["so we ship it on Friday"]);
}

#[test]
fn a_command_that_runs_out_of_time_changes_nothing() {
    let model = SlowPolisher::new(Some("Too late."));
    let mut h = command_mode(" Make this shorter.", model.clone());
    h.editing();
    h.pump_until("the model to get the command", |_| model.requests() == 1);
    h.advance(19_999);
    assert_eq!(h.phase(), DictationPhase::Processing);
    h.advance(1);
    assert_eq!(h.notice(), Some(NoticeKind::CommandTimedOut));
    h.settle();
    assert!(h.inserted().is_empty());
    assert_eq!(model.requests(), 1);
}

#[test]
fn without_a_language_model_command_mode_only_shows_the_notice() {
    let mut h = Harness::new(Setup::default());
    h.send(Event::HotkeyPressed(CommandMode));
    assert_eq!(h.notice(), Some(NoticeKind::CommandNeedsModel));
    assert_eq!(h.phase(), DictationPhase::Notice);
    assert!(h.runtime.capturing.is_none(), "the microphone stays off");
    let phases: Vec<_> = lock(&h.sink.states).iter().map(|s| s.phase).collect();
    assert_eq!(phases, vec![DictationPhase::Notice]);
}

#[test]
fn with_nothing_selected_command_mode_writes_at_the_cursor() {
    let model = FakePolisher::commands("Thursday works for me.");
    let mut h = command_mode(" Reply saying I can do Thursday.", model.clone());
    lock(&h.desktop.focused).around = Some(CursorContext::new("Hi Amelia, ", "", ""));
    h.command();
    h.pump_until("the Landing notice", |h| {
        h.notice() == Some(NoticeKind::Landed)
    });
    assert_eq!(h.inserted(), vec!["Thursday works for me."]);
    let requests = model.command_requests();
    assert_eq!(requests[0].instruction, "Reply saying I can do Thursday.");
    assert_eq!(requests[0].selection, "");
    assert_eq!(
        *lock(&h.desktop.selection_copies),
        0,
        "the field exposes its text, so nothing is copied"
    );
}

#[test]
fn with_no_text_field_the_commands_result_is_copied_with_the_notice() {
    let model = FakePolisher::commands("Thursday works for me.");
    let mut h = command_mode(" Reply saying I can do Thursday.", model.clone());
    *lock(&h.desktop.selection_copy) = Some("Copied files".into());
    *lock(&h.desktop.focused) = FocusedField {
        editable: Editable::No,
        around: None,
    };
    h.command();
    h.pump_until("a notice", |h| h.notice().is_some());
    assert_eq!(h.notice(), Some(NoticeKind::Copied));
    assert_eq!(h.copied(), vec!["Thursday works for me."]);
    assert!(h.inserted().is_empty(), "nothing was pasted");
    assert_eq!(model.command_requests()[0].selection, "");
    assert_eq!(
        *lock(&h.desktop.selection_copies),
        0,
        "nothing is copied where no text field has focus"
    );
}

#[test]
fn where_the_app_hides_its_text_the_selection_is_copied() {
    let model = FakePolisher::commands("Sorry, I can't make Thursday.");
    let mut h = command_mode(" Make this shorter.", model.clone());
    *lock(&h.desktop.selection_copy) = Some(SELECTED.into());
    *lock(&h.desktop.focused) = FocusedField::unknown();
    h.command();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(*lock(&h.desktop.selection_copies), 1);
    assert_eq!(model.command_requests()[0].selection, SELECTED);
    assert_eq!(h.inserted(), vec!["Sorry, I can't make Thursday."]);
    assert!(
        h.copied().is_empty(),
        "the result is pasted, not left copied"
    );
}

#[test]
fn where_the_app_hides_its_text_and_nothing_is_copied_the_result_goes_at_the_cursor() {
    let model = FakePolisher::commands("Thursday works for me.");
    let mut h = command_mode(" Reply saying I can do Thursday.", model.clone());
    *lock(&h.desktop.focused) = FocusedField::unknown();
    h.command();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(*lock(&h.desktop.selection_copies), 1);
    assert_eq!(model.command_requests()[0].selection, "");
    assert_eq!(h.inserted(), vec!["Thursday works for me."]);
}

fn notes() -> AppInfo {
    AppInfo {
        name: "Notes".into(),
        id: Some("com.apple.Notes".into()),
    }
}

/// One dictation into Notes whose focused field is `editable`; returns the
/// notice it ended with.
fn dictate_into_notes(h: &mut Harness, editable: Editable) -> Option<tw_core::Notice> {
    *lock(&h.desktop.frontmost) = Some(notes());
    *lock(&h.desktop.focused) = FocusedField {
        editable,
        around: None,
    };
    h.hold_and_release();
    h.pump_until("a notice", |h| h.notice().is_some());
    h.view().notice
}

#[test]
fn a_paste_shows_the_landing_notice_for_the_app_that_received_it() {
    let mut h = Harness::new(Setup::default());
    let notice = dictate_into_notes(&mut h, Editable::Yes).unwrap();
    assert_eq!(notice.kind, NoticeKind::Landed);
    assert_eq!(notice.text, "Pasted into Notes");
    assert_eq!(notice.app, Some(notes()));
    assert_eq!(h.inserted(), vec!["Hello world."]);
    assert!(h.copied().is_empty());
}

#[test]
fn with_no_text_field_the_text_is_copied_and_left_on_the_clipboard() {
    let mut h = Harness::new(Setup::default());
    h.data
        .settings
        .update(|s| s.landing_notice = false)
        .unwrap();
    let notice = dictate_into_notes(&mut h, Editable::No).unwrap();
    assert_eq!(notice.kind, NoticeKind::Copied);
    assert_eq!(notice.text, "Copied to clipboard");
    assert_eq!(notice.app, Some(notes()));
    assert_eq!(h.copied(), vec!["Hello world."]);
    assert!(h.inserted().is_empty(), "nothing was pasted");
    assert_eq!(h.data.history.get().entries().len(), 1);
}

#[test]
fn when_the_field_is_unknown_the_text_is_pasted_as_before() {
    let mut h = Harness::new(Setup::default());
    let notice = dictate_into_notes(&mut h, Editable::Unknown).unwrap();
    assert_eq!(notice.kind, NoticeKind::Landed);
    assert_eq!(h.inserted(), vec!["Hello world."]);
    assert!(h.copied().is_empty());
}

#[test]
fn with_the_landing_notice_off_a_paste_shows_nothing() {
    let mut h = Harness::new(Setup::default());
    h.data
        .settings
        .update(|s| s.landing_notice = false)
        .unwrap();
    *lock(&h.desktop.frontmost) = Some(notes());
    assert_eq!(h.dictate(), "Hello world.");
    // The insertion thread reports right after pasting.
    while let Ok(msg) = h.rx.recv_timeout(Duration::from_millis(200)) {
        h.runtime.handle(msg, h.now);
    }
    assert_eq!(h.phase(), DictationPhase::Idle);
    assert_eq!(h.notice(), None);
}

#[test]
fn a_commands_result_shows_the_landing_notice_too() {
    let mut h = command_mode(" Make this shorter.", FakePolisher::commands("Short."));
    *lock(&h.desktop.frontmost) = Some(notes());
    h.command();
    h.pump_until("a notice", |h| h.notice().is_some());
    assert_eq!(h.notice(), Some(NoticeKind::Landed));
    assert_eq!(h.inserted(), vec!["Short."]);
}

#[test]
fn skill_names_spell_slash_commands_and_named_skills() {
    let model = FakePolisher::new(|r| Some(r.text.clone()));
    let (mut h, whisper) = developer_harness(
        " Slash code reviews. Then run the security review skill.",
        Some(model.clone()),
    );
    *lock(&h.desktop.skills) = Some(vec!["code-review".into(), "security-review".into()]);
    assert_eq!(
        h.dictate(),
        "/code-review. Then run the security-review skill"
    );
    let prompt = lock(&whisper.prompts)[0].clone().unwrap_or_default();
    assert!(prompt.contains("code-review"), "{prompt}");
    let request = &model.requests()[0];
    assert!(request.vocabulary.contains(&"security-review".to_owned()));
}

#[test]
fn skill_lookups_use_the_extra_folders_and_the_project_switch() {
    let (mut h, _) = developer_harness(" Slash fix bug.", None);
    h.data
        .settings
        .update(|s| s.extra_skill_folders = vec!["/team/skills".into()])
        .unwrap();
    assert_eq!(h.dictate(), "/fix-bug");
    let lookups = lock(&h.desktop.skill_lookups).clone();
    assert_eq!(
        lookups.last(),
        Some(&(true, vec!["/team/skills".to_owned()]))
    );

    h.pump_until("idle", |h| h.phase() == DictationPhase::Idle);
    h.data
        .settings
        .update(|s| {
            let off = tw_core::groups::AppGroupUpdate {
                use_project_names: Some(false),
                ..Default::default()
            };
            s.app_groups
                .update(tw_core::groups::DEVELOPER_TOOLS_ID, off)
                .unwrap();
        })
        .unwrap();
    h.dictate();
    let lookups = lock(&h.desktop.skill_lookups).clone();
    assert_eq!(
        lookups.last().map(|l| l.0),
        Some(false),
        "no Project skills"
    );
}

#[test]
fn apps_outside_developer_groups_get_no_skill_names() {
    let (mut h, _) = developer_harness(" Use the code review skill.", None);
    *lock(&h.desktop.skills) = Some(vec!["code-review".into()]);
    *lock(&h.desktop.frontmost) = Some(AppInfo {
        name: "Notes".into(),
        id: Some("com.apple.Notes".into()),
    });
    assert_eq!(h.dictate(), "Use the code review skill.");
    assert!(lock(&h.desktop.skill_lookups).is_empty());
}

fn write_in(h: &Harness, group: &str, code: &str) {
    h.data
        .settings
        .update(|s| {
            let update = tw_core::groups::AppGroupUpdate {
                write_in: Some(Some(code.into())),
                ..Default::default()
            };
            s.app_groups.update(group, update).unwrap();
        })
        .unwrap();
}

#[test]
fn the_groups_write_in_language_reaches_the_model_and_its_answer_is_pasted() {
    let model = FakePolisher::new(|_| Some("We can meet tomorrow at the office.".into()));
    let mut h = Harness::new(Setup {
        text: " Wir können uns morgen im Büro treffen.",
        polisher: Some(model.clone()),
        ..Setup::default()
    });
    write_in(&h, tw_core::groups::WORK_MESSAGES_ID, "en");
    *lock(&h.desktop.frontmost) = Some(AppInfo {
        name: "Slack".into(),
        id: Some("com.tinyspeck.slackmacgap".into()),
    });
    assert_eq!(h.dictate(), "We can meet tomorrow at the office.");
    let requests = model.requests();
    assert_eq!(requests[0].write_in.as_deref(), Some("en"));
    let prompt = tw_core::text::polish::build_prompt(&requests[0]);
    assert!(prompt.system.contains("Reply in English"));

    // Other still writes in the language the user speaks.
    *lock(&h.desktop.frontmost) = None;
    h.dictate();
    assert_eq!(model.requests()[1].write_in, None);
}

#[test]
fn command_mode_gets_the_groups_write_in_language() {
    let model = FakePolisher::commands("I'll be late tomorrow.");
    let mut h = command_mode(" Schreib, dass ich morgen später komme.", model.clone());
    write_in(&h, tw_core::groups::OTHER_GROUP_ID, "en");
    h.command();
    h.pump_until("insertion", |h| !h.inserted().is_empty());
    assert_eq!(model.command_requests()[0].write_in.as_deref(), Some("en"));
}
