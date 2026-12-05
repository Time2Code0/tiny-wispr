# Dictation runtime

The dictation flow has two halves:

- **The machine** (`crates/tw-core/src/dictation/machine.rs`): a pure reducer. Given the current `State`, an `Event` and the time, it returns the next `State` and a list of `Effect`s. No I/O, no clock, no threads.
- **The runtime** (`src-tauri/src/dictation/runtime.rs`): one thread, `tw-dictation`, that owns the state, feeds events into the machine and performs the effects it asks for.

Almost all behaviour (what a short tap does, when Undo is offered, what a second press means) lives in the machine and is covered by its tests. The runtime is plumbing.

## The machine

```rust
pub fn step(state: &State, event: Event, now: Instant) -> (State, Vec<Effect>)
```

`Instant` is milliseconds on a monotonic clock the caller owns. The machine never reads a clock: if it needs to be woken later, it returns `Effect::StartTimer { id, after_ms }` and gets `Event::TimerFired(id)` back.

### Phases

```text
 Idle ──start──► Listening ──finish──► Processing ──inserted / notice──► Idle
   ▲                │  │                   │
   └─ cancel ───────┘  └── cancel ─────────┘   (cancel keeps the audio for Undo)
```

While Processing is at the Polishing stage, cancel (`Esc` or ✕) doesn't leave the phase: it skips Polish (`SkipPolish`) and the job ends with the text from before Polish. Polish running out of time does the same and adds the `polishTimedOut` notice. See [Text pipeline](text-pipeline.md#time-limit-and-skipping-polish).

### Command Mode

A Command Mode job is a `Press::Command` session (`DictationMode::Command`) that ends in a Processing stage of `Editing`. The runtime sends `LanguageModelChecked { available }` just before every Command Mode press (from `Polisher::active`), so the machine knows without reading settings: without a model the press only shows `commandNeedsModel` ("Command Mode needs a language model" · Open models) and the microphone stays off. Pressing `⌃` while push to talk (`fn`) is held turns that hold into a command. Releasing the shortcut after `MIN_HOLD_MS` emits `FinishCommand`, sooner cancels silently; a foreign key in the first second cancels silently, as for push to talk.

The runtime reports `CommandStarted { words }` (the selection's length) when the model starts, which starts the same `PolishLimit` timer as Polish. When it fires, or on cancel while Listening or Processing, the machine emits `CancelCommand`, goes Idle and shows `commandTimedOut` ("Command took too long") or `cancelled` ("Command cancelled", no Undo); whatever the model answers later is ignored. A `Transcript` outcome is inserted over the selection, or at the cursor when nothing was selected, and sets paste-last, but records no history. Its `editable` comes from the same focused-field read, so with no text field the result is copied (`Copied` notice) like any other insertion.

`DictationPhase` as the UI sees it is `idle`, `listening`, `processing` or `notice`. Internally a *notice* is not a phase but a layer: it sits on top of any phase, is the whole picture in Idle, and shows above the pill otherwise. A new dictation replaces the current notice.

Inside Listening, the session is one of three `Press` states:

| Press | Meaning |
| --- | --- |
| `Held` | Push to talk is down. A hold or a tap is decided on release. |
| `Tapped` | Released in under 500 ms. Capture keeps running for 500 ms waiting for a second press; a timer ends it silently. |
| `HandsFree` | Locked by a double-tap, the hands-free shortcut or a pill click. |

### Constants

Defined in `crates/tw-core/src/dictation/mod.rs`:

| Constant | Value | Meaning |
| --- | --- | --- |
| `MIN_HOLD_MS` | 500 | A shorter press doesn't paste |
| `DOUBLE_TAP_MS` | 500 | Window for the second tap; a press this soon after hands-free began cancels instead of stopping |
| `FOREIGN_SHORTCUT_WINDOW_MS` | 1000 | Another shortcut that uses the hold's keys cancels silently within this time |
| `SESSION_WARN_MS` | 19 min | A notice is shown |
| `SESSION_LIMIT_MS` | 20 min | The session ends and is transcribed |
| `model_time_limit_ms(words)` | 20 s + 10 s per 100 words beyond 100 | Polish or a command runs out of time |

### Events

Inputs, in `machine.rs`:

- From the key stream: `HotkeyPressed`, `HotkeyReleased`, `ForeignKey`, `HotkeysSuspended` (while the shortcut recorder is open).
- From commands and the UI: `StartRequested` (always hands-free), `StopRequested`, `CancelRequested`, `UndoRequested`, `PasteLastRequested`, `OpenSettingsRequested`.
- From the runtime before a Command Mode press: `LanguageModelChecked { available }`.
- From timers: `TimerFired(SecondTap | SessionWarning | SessionLimit | PolishLimit | NoticeDismiss)`.
- Reports from the runtime: `CaptureStarted`, `CaptureFailed`, `CaptureLost`, `PolishStarted { words }`, `CommandStarted { words }`, `Processed { outcome }`, `InsertFailed`, `Inserted { app, delivery, landing_notice }`.

### Effects

`StartCapture`, `FinishCapture`, `FinishCommand`, `CancelCommand`, `CancelCapture { keep_for_undo }`, `CancelProcessing`, `SkipPolish`, `ProcessKeptAudio { kept, job }`, `DiscardKeptAudio`, `Insert`, `RecordHistory`, `PlaySound`, `StartTimer`, `CancelTimer`, `OpenSettings`, and `Emit(DictationState)` which becomes the `dictation:state` event.

### Job ids

Every capture, processing job and notice carries an id. A late result, a stale timer or an expired Undo offer arrives with an id that doesn't match the current one and is ignored. That is how the machine stays right with threads reporting back in any order: when you add an effect that reports back asynchronously, give it the job id and check it.

### Changing the machine

1. Add a test first. The tests in `machine.rs` are written as sequences (`m.press(0, PushToTalk)`, `m.release(300, PushToTalk)` …) and read like a specification.
2. Keep it pure. If you need the clock, the OS or a setting, make it an input event or an effect.
3. If you add a `DictationState` field or a notice kind, mirror it in `src/lib/ipc/types.ts` and the mock ([IPC](ipc.md)).

## The key stream

```text
tw-os KeyListener ──Msg::Key──► Runtime::on_key
                                   │  if the shortcut recorder is open: send HotkeyCapture to the UI, stop
                                   ▼
                              hotkey::Matcher::handle(key, &shortcuts)  ──► [HotkeySignal]
                                   ▼
                              Event::from(signal) → dispatch
```

`Matcher` (`tw-core/src/hotkey.rs`) turns raw key transitions into bindings pressed and released:

- A binding is pressed on the key-down that makes exactly its keys held, and released as soon as any of its keys is up. Letting go of Space in `fn Space` never presses push to talk.
- *Hand-over*: when a key-down turns one held binding into another (`fn`, then Space), the new binding's `Pressed` comes first and the old one's `Released` second, so the machine sees hands-free begin while push to talk is still down and the release isn't mistaken for a short tap.
- A key-down that completes no binding while one is held is a `ForeignKey`: the user is typing another shortcut.

After every event, `sync_swallowed` recomputes which combos the OS listener must hide from the focused app (`hotkey::swallow_set`): the completing key of `fn Space` or `⌃⌘V` is swallowed so it never reaches the app. Cancel (`Esc`) is only swallowed while dictating. Modifier-only bindings are never swallowed.

Shortcut validation (`validate`, the `HotkeyIssue` messages, the reserved-shortcut tables per OS) is also in `hotkey.rs`. `Shortcuts` holds five bindings, Command Mode's included (`fn ⌃` on macOS, `Ctrl+Win+Alt` elsewhere). `Settings.dictation_mode` (hold to talk, or press to start and press again to stop) is in the settings type, the IPC types and the defaults, but no runtime code or settings page reads it: push to talk always behaves as hold to talk with a double-tap for hands-free.

## The runtime

`Dictation::spawn` starts the `tw-dictation` thread and returns a handle (`AppState.dictation`). Everything talks to it with `Msg`:

| `Msg` | Sent by |
| --- | --- |
| `Event(event)` | Commands (`start_dictation` …), the pill, tray |
| `Key(event)` | The key listener |
| `Captured { job, recording }` | The audio thread when a stop or cancel finishes |
| `CaptureLost` | The audio source when the microphone disappears |
| `Processed { job, outcome }` | A `tw-pipeline` thread |
| `HotkeyCapture(bool)` | `start_hotkey_capture`, `stop_hotkey_capture` |
| `MicTest(..)` | `start_mic_test`, `stop_mic_test` |
| `SettingsChanged` | `update_settings`, to refresh what is swallowed |
| `Shutdown` | App exit |

The loop waits on the channel with a timeout set by the earliest timer, fires due timers, and handles messages. `dispatch` runs the machine and performs each effect; effects may queue more events (`CaptureFailed` when no model is installed) which are handled in the same pass.

### What the effects do

| Effect | Runtime action |
| --- | --- |
| `StartCapture` | Fails with `NoModel` if no voice model is installed. Otherwise asks the audio thread to open the microphone, and starts loading the voice model on another thread. The model is held (`model_hold`) until the capture ends, so the idle unload can't drop it mid-sentence. |
| `FinishCapture` | Marks the job `Pending::Process`; when the audio thread returns the `Recording`, spawns a `tw-pipeline` thread. |
| `FinishCommand` | The same with `Pending::Command`: the thread runs `command::process` instead. |
| `CancelCommand` | Sets the running job's cancel flag and calls `Polisher::cancel`, or forgets the pending capture. No audio is kept. The flag is passed to `Polisher::command` too, so a cancel that lands before the model request starts still stops it. |
| `CancelCapture { keep_for_undo }` | Stops the audio; keeps the samples in `kept` under the job id if Undo may be asked for. |
| `CancelProcessing` | Sets the job's `AtomicBool`, which the pipeline checks between steps, and keeps its audio. |
| `SkipPolish` | Sets the job's `skip_polish` flag and calls `Polisher::cancel`; the pipeline then finishes with the text from before Polish. `Polisher::polish` gets the same flag, for a skip that lands before the request starts. |
| `ProcessKeptAudio` | Undo: runs the kept samples as a new job. |
| `Insert { editable }` | Remembers the text for paste-last and `copy_last_transcript`, then spawns a thread that calls `insertion::deliver`: when `editable` is `No` it calls `Desktop::copy` (the text stays on the clipboard), otherwise `Desktop::insert`, which blocks until the modifier keys are up. On success sends `Inserted` with the frontmost app and the `landing_notice` setting; the machine shows the Landing notice (`Landed`, 1.5 s, not over another notice, not when the setting is off) or `Copied` (always). On failure sends `InsertFailed`. `editable` comes from the focused field read during processing (`Transcript.editable`); paste-last sends `Unknown`. |
| `RecordHistory` | Builds a `HistoryEntry`, saves it with the fixes count, tells the UI (`history:changed`). |
| `PlaySound` | Skipped when the `sounds` setting is off. |
| `Emit` | Stores the view for `get_dictation_state`, calls `Sink::state`. |

### The pipeline thread

`dictation/pipeline.rs::process` turns samples into an `Outcome` (`Transcript`, `NoSpeech` or `Failed(Problem)`). It returns `None` when cancelled, and the machine wants no answer. The steps are on [Text pipeline](text-pipeline.md#the-whole-path). The same function serves file transcription (`files.rs`).

`dictation/command.rs::process` is the Command Mode job: the instruction through Whisper (`pipeline::transcribe`, shared with dictation), then `read_selection`, then `Polisher::command` with a `CommandRequest` (instruction, selection, the frontmost app's group Style and type, dictionary words, Instructions). None of the text rules run on either side. `read_selection` reads `Desktop::focused_field()` and returns the selection (empty when nothing is selected) with `editable`. When `around` is `None` (the app doesn't expose its text) and the field isn't `Editable::No`, it falls back to `Desktop::copy_selection()`, the copy keystroke with the clipboard put back ([OS integration](os-integration.md)). With `Editable::No` nothing is copied, because the shortcut could copy files there. A failed or empty copy counts as nothing selected. An empty selection asks the model to draft new text (the draft prompt in `tw_core::text::command`), which goes in at the cursor. The cancel flag is checked before the selection is read and before and after the model runs.

### The traits

`dictation/mod.rs` defines what the runtime depends on. `Deps` bundles them with `Data` and `Keys`.

| Trait | Real implementation | What it hides |
| --- | --- | --- |
| `AudioSource` | `MicSource` (`desktop.rs`, wraps `tw_audio::Recorder`) | The microphone |
| `Desktop` | `SystemDesktop` | Frontmost app, focused field (read after transcription, passed to Polish, never stored), insertion, copy, sounds, microphone-denied check |
| `Transcribers` | `WhisperModels` (`engine.rs`) | Loading and caching the Whisper model |
| `Polisher` | `LlmPolish` (`polish.rs`) | The worker process: `polish`, `command`, `cancel` |
| `Sink` | `AppSink` (`sink.rs`) | Events to windows |

`runtime/tests.rs` drives the whole runtime with fakes of these. `smoke.rs` (debug builds only) replaces `AudioSource` and `Desktop` with a WAV file and a text file; see [Testing](../operations/testing.md#the-smoke-run).

### Shutdown

`shutdown` in `lib.rs` cancels file jobs, stops the runtime, removes the key listener, ends the LLM worker and **unloads the voice model**. The last one matters: ggml's Metal backend aborts the process at exit if a model is still loaded, so `WhisperModels::unload` waits up to three seconds for a cancelled transcription to let go of it.
