# Text pipeline

Whisper's output is raw: right words, but with fillers, no spoken punctuation turned into symbols, and no knowledge of your names, snippets or the app you're writing in. The text pipeline fixes that. The rule-based steps live in `crates/tw-core/src/text/` (pure, unit-tested, no I/O). The orchestration, which has to talk to Whisper, the language model and the OS, is in `src-tauri/src/dictation/pipeline.rs`.

## The whole path

`pipeline::process(deps, samples, cancel, polish_started, skip_polish) -> Option<Outcome>`:

```text
samples (16 kHz mono f32)
  │
  ├─ all zeros and the OS says the mic is denied?    → Failed(MicrophoneDenied)
  ├─ vad::has_speech?  no                            → NoSpeech
  ├─ transcribers.load(settings)                     → Failed(NoModel) …
  ├─ vad::trim_silence(samples)
  ├─ Whisper transcribe (options: language(s), vocabulary prompt)
  ├─ tw_stt::clean_transcript   strips [BLANK_AUDIO], (music), ♪, invented phrases. Empty → NoSpeech
  ├─ desktop.frontmost_app()    → groups::group_for_app → App group's Style and Group type
  │
  ├─ pipeline::prepare   (Basic cleanup is skipped at cleanup None)
  │      format_spoken      "comma" → ","
  │      remove_fillers     "um", stutters
  │      apply_dictionary   corrections, then casing
  │      developer::code    Developer groups: spoken symbols and case commands
  │                         become code, each piece a placeholder
  │      project::name_files Developer groups using Project file names: spoken
  │                         file names spelled as in the Project, "at …" a mention
  │      skills::name_skills Developer groups: "slash …" a command, "… skill"
  │                         the skill's exact name
  │      snippets           a trigger alone → exactly its expansion, no Polish;
  │                         otherwise each expansion becomes a placeholder
  ├─ Polish, part by part (cleanup ≠ None, a language model active, more than two words)
  ├─ Prepared::finish
  │      with an answer:    apply_dictionary again → whitespace
  │      without one:       apply_style → whitespace
  │      then:              finish_developer (Developer groups) → expansions and code back
  └─ Transcript { raw, text, app, fixes }
```

This is the order decided in [ADR 0001](../adr/0001-language-model-polish-order.md). The model works from the corrected words, can't rewrite a Snippet expansion, and decides the Style itself; the rules keep only what is exact.

The Developer rules sit on both sides of Polish so it can't undo them. Before it, after the dictionary (so a case command or path uses the corrected word), `developer::code` turns spoken symbols and case commands into code, and each piece of code is protected like a Snippet expansion: a private-use character in the text (`CODE_BASE`) and `[[n]]` for the model. After it, `finish_developer` runs on the joined text, with or without an answer: no capital at the start (dictionary proper nouns keep theirs), no final period, straight quotes. It runs on the marked text, so expansions and code are never touched. The prompt's Developer line asks for the same, and its example answers are finished the same way. None of this runs at cleanup None.

`None` is returned when `cancel` was set: the machine has moved on and wants no answer. A cancel flag is checked after transcription and after polish.

`format()` in the same file is the part after Whisper. File transcription calls it per paragraph, and the Style page's live example (`test_polish`) calls `pipeline::run`, the same steps without a model.

## Cleanup levels

`CleanupLevel::{None, Light, Medium}`. At `None` only the dictionary and snippets run: the raw text, plus what the user explicitly configured, with no Polish and no Style rules. Light and Medium run every step. The level also picks the prompt for the language model.

`PipelineContext { level, style, group_type, dictionary, snippets }` carries everything a rule needs. `prepare` counts what the steps before Polish changed (`Fixes`), and the "fixes made" stat counts only `fillers_removed + dictionary_fixes`: spoken commands and snippets are things the user asked for, not corrections. The second dictionary pass isn't counted: it only undoes what the model changed.

## Polish and its fallback

`pipeline::prepare(raw, ctx)` returns a `Prepared`. Its `requests(base)` gives one `PolishRequest` per part, each a copy of `base` (level, Style, Group type, dictionary words, the text around the cursor) with the part's text and placeholders. The base also carries the `InstructionLayers` (user, then the frontmost app's group, then the app by `groups::app_id`; `pipeline::instruction_layers`), which `process` and Command Mode read from `Data.instructions` for every dictation (the file job uses Other's group layer and no app), so an edit to the file applies to the next one. It is empty when the dictation skips Polish: Cleanup level None, one or two words, or a dictation that is only a Snippet trigger. Text that already reads cleanly is polished like any other.

Parts come from `split_for_polish`: the text is cut at sentence ends into pieces of about `CHUNK_WORDS` (50), because small models copy a long input unchanged instead of editing it, and between words after `MAX_PART_WORDS` (200) when there is no sentence end. There is no upper limit on length: a long dictation is polished part by part, and the parts are joined as paragraphs.

Snippet expansions reach the model as numbered placeholders, `[[1]]`, `[[2]]`, in the order they appear in the part, and the request lists them in `placeholders`. The model must return each exactly once and unchanged.

`Prepared::finish(answers, ctx)` takes the model's answer per request, `None` where it failed:

- An answer whose placeholders don't match (`check_placeholders`: one lost, changed, repeated or invented) counts as failed.
- A part with an answer gets the dictionary again, its expansions back and whitespace cleanup. No Style rule runs after the model: the Style was part of the prompt.
- A part without one gets the Style rules on its text as it was before Polish.
- When no part has an answer, or there was no model, the Style rules run on the whole text before Polish, so a short dictation that fails looks exactly as it would without a model.

Every failure (no model, a rejected answer, a lost placeholder, a worker error, the time limit, `Esc` while polishing) therefore pastes the text as it was just before Polish with the Style rules applied. Polish can only improve a dictation, never lose it.

## Time limit and skipping Polish

`format()` calls `polish_started(words)` with the number of words sent to the model, all parts together. The state machine turns that into a `PolishLimit` timer of `model_time_limit_ms(words)` (`tw-core/src/dictation/mod.rs`): 20 s, plus 100 ms per word beyond the first 100. Command Mode uses the same function, with the selection's word count. The limit is a machine timer, so it runs on the runtime's clock and tests advance it instead of sleeping.

When the timer fires, or on `Esc` or ✕ while the stage is Polishing, the machine emits `SkipPolish`. The runtime sets the job's `skip_polish` flag and calls `Polisher::cancel`, which ends the running worker request. `format()` asks for no more parts once the flag is set and drops any answer that comes back after it, so a late answer is never pasted; every part without an answer falls back as above. After a time-out the machine shows the `polishTimedOut` notice once the text is inserted; after `Esc` there is no notice. File transcription has no time limit and passes a flag that is never set.

## The rule-based steps

Each is a module in `tw-core/src/text/`. They are string functions with long tests: read the tests before changing one, they record the cases that went wrong.

| Module | Does | Care taken |
| --- | --- | --- |
| `spoken.rs` | Spoken punctuation and breaks (`COMMANDS` table: period, comma, question mark, new line, new paragraph …) | Words that are *mentioned* rather than *dictated* stay words: "remove the comma" (`MENTION_BEFORE`), "trial period" (`PERIOD_COMPOUNDS`), "colon cancer". Also absorbs the punctuation Whisper already put around a command. |
| `fillers.rs` | Hesitation sounds ("um", "uh", "hmm") and stutters ("the the") | Only function words count as stutters ("that that" can be correct). "er" is a filler only where Whisper marked a pause after it (it is German for "he"). "uh huh" is an answer. |
| `dictionary.rs` | Corrections and casing from the user's dictionary; the Whisper vocabulary prompt | Whole-word, case-insensitive, longest phrase first, newest entry wins. Possessives follow. |
| `snippets.rs` | Trigger → expansion | Expansions are swapped for private-use placeholder characters while later steps run, and for `[[n]]` in the text the model sees, so neither the model nor the style and whitespace rules touch them. A dictation that is only a trigger becomes exactly the expansion. |
| `developer.rs` | Developer groups: spoken symbols (`SYMBOLS`, each infix, prefix or backtick) and case commands (`CASES`) become code; `finish_developer` | "at" becomes `@` only at a sentence start or before code. Two dashes or a dash before one letter are a flag (`--force`, `-l`). A case command takes words until punctuation, a symbol, another command or a word in `CASE_STOP`. Commas Whisper puts around a symbol word go. Code at a sentence start gets its first word lowercased. |
| `names.rs` | Loose matching against a list of real names (`Names::find`), for Project file names and skill names | Key: lowercase letters and digits only. Keys under 3 letters never match. Up to 0, 1 or 2 letters may differ (keys under 5, under 10, longer), one more when every word's Soundex matches (a name's words are split at symbols and camelCase). Names that tie are all returned; the caller decides. |
| `skills.rs` | Developer groups: skill names in `prepare`, after `name_files` (`name_skills`) | Code `/word` (from "slash" at a sentence start, see `developer::code`) plus up to 3 more words: the closest skill name, the longest on a tie, becomes `/name`. Mid-sentence code `word/word` (one slash, a plain word before it) does the same and keeps the word before, `word /name`; with no skill it stays a path. With none at a sentence start, 2–3 words that end the sentence (end, `.`, `!`, `?`, line break) become `/words-joined-by-dashes`, lowercase; else nothing changes. Up to 4 words or code pieces just before the word "skill" become the skill's name when one matches. Ambiguous names match nothing. Shares `project::replace` with file names. Runs on `PipelineContext.skill_names`. |
| `project.rs` | Developer groups: Project file names in `prepare`, after `developer::code` (`name_files`); `project_vocabulary` for Whisper and Polish | A phrase is 1–4 words or code pieces that contain code (a spoken symbol) or follow the word "at". It must keep the spoken extension, and a spoken `/` matches the same number of trailing path parts. A mention ("at …" or code starting with `@`) becomes `@path` when one file has the name, `@name` otherwise. The closest match wins, then the longest; ties between different spellings match nothing. Matches become code pieces, so Polish keeps them. Runs only when `PipelineContext.project_files` isn't empty. |
| `style.rs` | Capitals and final punctuation per `WritingStyle` and `GroupType` | Every Style works with every Group type. URLs, emails, paths and code keep their case. Casual in a Messages group drops the final period only in short messages and not after an abbreviation or an ellipsis. Dictionary words keep their capitals in very casual. |
| `words.rs` | Tokenising, `count_words` | Shared by all of the above |

Input rules for dictionary entries and snippets (`validate_dictionary_entry`, `validate_snippet`) are in the same modules and return an `InputError` with the message the UI shows. Limits: `MAX_PHRASE_CHARS` (60), `MAX_EXPANSION_CHARS` (4,000).

### Vocabulary hint for Whisper

`vocabulary_prompt(entries, WHISPER_PROMPT_BYTES)` builds `Vocabulary: A, B, C.` (newest first, within 600 bytes) and is passed as Whisper's initial prompt. In a Developer group with a Project, up to 20 of its file names (`project_vocabulary`: those with capitals, `-` or `_`, shallowest first) follow the dictionary words while the prompt stays within the 600 bytes, and all 20 go to Polish as names to spell exactly. Up to 20 skill names go first, the same way. It's phrased as a labelled sentence on purpose: a bare list makes small models treat speech that repeats it as already transcribed.

## The language model step

`tw-core/src/text/polish.rs` builds the prompt and judges the output; `tw-llm/src/polisher.rs` runs it.

**What the model is asked** (`build_prompt`): a system message with `LIGHT_RULES` or `MEDIUM_RULES`, a rule for the group's Style (formal, casual, very casual or excited, with a greeting and sign-off on their own lines for email in every Style and no final period for casual messages), a line naming the Group type (a chat message, an email, a document, a code editor or terminal), the dictionary words ("Spell these words exactly like this"), the placeholders to keep when there are any, `COMMON_RULES`, then, when any layer has text, the user's Instructions in `<instructions>` tags after an intro that lets them change spelling, wording, tone and format but not the transcript's role (`instructions_block`), then, when it is known, the text around the cursor in `<context>` tags (`<before_cursor>`, `<selection>`, `<after_cursor>`; our tag names are removed from the text) and a line saying it is not part of the transcript, with a rule earlier among the rules to take names' spelling from it and never copy it, then five worked examples as earlier chat turns (English, a question that must *not* be answered, a prompt-injection attempt that must be cleaned, not obeyed, Spanish and German), plus one with a placeholder when the transcript has placeholders. The examples' answers have the Style rules applied, so they show the model what the Style looks like. The transcript goes in `<transcript>` tags, and `</transcript>` is the stop sequence. The prompt says to reply in the transcript's language, unless the group has a "Write in" language (`PolishRequest::write_in`, an ISO code): then the intro, the Medium rewording rule and the reply rule name that language and ask to clean up, then translate; examples answered in another language are dropped, and one cleanup-and-translate example (`TRANSLATION_EXAMPLES`, for English, German, Spanish, French, Italian, Portuguese and Dutch) is added. The runtime takes it from the group (`PolishContext::write_in`); the file job passes `None`, so a transcript stays in the recording's language. Everything before the `<instructions>` block is the Default instructions: always first, never shown, not editable. The layers don't change the examples.

**One request** (`LlmPolisher::polish_timed`):

1. `should_polish`: not at `None`, never for one or two words. Otherwise `PolishError::Skipped`.
2. The model is loaded in the worker if needed.
3. `split_for_polish` runs again, so a caller that passes a whole dictation (the eval, the worker test) gets the same parts. Each part is one completion.
4. Each answer is passed through `sanitize_output` (strips `<think>` blocks, code fences, transcript tags, "Here is the cleaned text:" preambles, trailing notes, wrapping quotes) and judged by `check_answer` (`is_acceptable`, then `check_placeholders`).

**What is rejected** (`RejectReason`): empty, far longer than the input, far shorter, containing words that weren't said (`NewWords`; words of any Instructions layer count as said, so `check_answer` passes them to `new_words`), sharing too few words with the input (`Rewritten`, which catches translations and answers), or a placeholder lost or changed (`Placeholder`). Thresholds are looser at Medium, which is allowed to reword. In a group with a "Write in" language an answer that fails on length or shared words gets the translation checks instead (`is_acceptable_translation`): length measured in words, with each character of a script written without spaces (Chinese, Japanese, Thai…) counting half, against the same limits; a transcript with `?` must keep one (`Answered`); dictionary words that were said must still be there (`LostWord`); placeholders as before. Without "Write in", a translation is still `Rewritten`. `LlmPolish::polish` in the app logs the error and returns `None`, and `finish` falls back for that part.

**Command Mode** (`tw-core/src/text/command.rs`, `LlmPolisher::command`) has its own prompt (`build_command_prompt`): a system message that asks for the changed text only and to translate when asked, the Style rule (kept unless the instruction asks for another tone), the Group type line, the dictionary words, its own `COMMON_RULES` (change only what is asked; keep names, numbers, URLs and code), the Instructions block, then two examples as text in the system message (shorter; translate into German). The user turn is `<instruction>…</instruction><text>…</text>`; `</text>` and `<instruction>` are stop sequences. Examples as earlier chat turns made Qwen3-4B answer with nothing. `command_output` sanitises the answer as Polish does and rejects only an empty one: a command is meant to change the text, so the length and new-words checks don't apply. There is no fallback: a rejected or missing answer changes nothing.

With an empty selection the prompt drafts instead: `DRAFT_INTRO` (write the text the instruction asks for, ready to send, in the instruction's language, or the group's "Write in" language when it has one; `CommandRequest::write_in`, ignored when editing a selection), `DRAFT_RULES` (keep it short; keep names, numbers and addresses as said; plain text) and `DRAFT_EXAMPLES` (a reply, a short request), with the same Style, Group type, dictionary and Instructions lines, and at least `DRAFT_MIN_TOKENS` (384) to answer in. Drafting gets its own intro and examples because a draft sentence and example added to the editing prompt made Llama-3.2-3B stop shortening and Qwen3-4B stop translating to Spanish.

**Tuning.** `cargo run -p tw-llm --example polish_eval` scores a model on 42 dictated transcripts, including protected Snippets, each Style, Your instructions, a group or app layer that disagrees with yours and must win (`Case::group_instructions`, `Case::app_instructions`) and text around the cursor (`Case::instructions`), then seven "Write in" cases (`write in: …`: translations both ways, already in the target language, a question, an injection, dictionary words, a Snippet), then nine Command Mode cases (`command: …`, including two drafts with nothing selected, `translation: …`, and a draft in a "Write in" language). `--case <name part>` runs only the matching cases. Use it when changing the prompt, the examples, or the acceptance thresholds, and when adding a model to the catalog. It needs the model on disk (see [Testing](../operations/testing.md)).

## Adding a rule

1. Add the failing case to the module's tests first.
2. Keep it conservative: leaving a filler in is better than deleting a word the user said. When in doubt, don't touch the text. That is why backtracking ("scratch that"), numbered lists and the Style with a model are left to the language model: rules must not guess.
3. Return a fix count if the user would call it a correction.
4. If it needs a new field in `Settings` or the context, update the IPC types too ([IPC](ipc.md)).
