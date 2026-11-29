//! One dictation's audio to the text to insert: trim silence → speech? →
//! Whisper → the cleanup order of ADR 0001 (Basic cleanup, dictionary,
//! snippets, Polish, dictionary again).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tw_core::dictation::machine::{Outcome, Problem, Transcript};
use tw_core::groups::{self, AppGroup, GroupType};
use tw_core::instructions::InstructionLayers;
use tw_core::settings::Languages;
use tw_core::text::count_words;
use tw_core::text::pipeline::{self, PipelineContext};
use tw_core::text::polish::PolishRequest;
use tw_core::text::{AppInfo, CleanupLevel, WHISPER_PROMPT_BYTES, project_vocabulary};
use tw_core::{CursorContext, Settings};
use tw_stt::{SttError, TranscribeOptions};

use super::{Deps, Polisher};

/// Project file names added to Whisper's and the model's vocabulary.
const PROJECT_VOCABULARY: usize = 20;
/// Skill names added to Whisper's and the model's vocabulary.
const SKILL_VOCABULARY: usize = 20;

/// `None` when cancelled: the machine has moved on and wants no answer.
/// `polish_started` gets the number of words sent to the language model;
/// once `skip_polish` is set, no answer from it is used.
pub fn process(
    deps: &Deps,
    samples: &[f32],
    cancel: &AtomicBool,
    polish_started: &dyn Fn(u32),
    skip_polish: &AtomicBool,
) -> Option<Outcome> {
    let settings = deps.data.settings.get();
    let dictionary = deps.data.dictionary.get();
    let snippets = deps.data.snippets.get();
    let app = deps.desktop.frontmost_app();
    let group = group_of(&settings, app.as_ref());
    let files = project_files(deps, &settings, app.as_ref(), &group);
    let files: &[String] = files.as_deref().unwrap_or_default();
    let skills = skill_names(deps, &settings, app.as_ref(), &group);
    let skills: &[String] = skills.as_deref().unwrap_or_default();
    let mut vocabulary: Vec<String> = dictionary.iter().map(|e| e.word.clone()).collect();
    let mut whisper = vocabulary.clone();
    let skill_vocabulary = skills.iter().take(SKILL_VOCABULARY).cloned();
    for name in skill_vocabulary.chain(project_vocabulary(files, PROJECT_VOCABULARY)) {
        whisper.push(name.clone());
        if tw_stt::vocabulary_prompt(&whisper).is_some_and(|p| p.len() > WHISPER_PROMPT_BYTES) {
            whisper.pop();
        }
        vocabulary.push(name);
    }
    let raw = match transcribe(deps, samples, cancel, &settings, &whisper) {
        Ok(raw) => raw,
        Err(outcome) => return outcome,
    };

    let field = deps.desktop.focused_field();
    let ctx = PipelineContext {
        level: settings.cleanup_level,
        style: group.style,
        group_type: group.group_type,
        dictionary: &dictionary,
        snippets: &snippets,
        project_files: files,
        skill_names: skills,
    };
    let (text, fixes) = format(
        deps.polisher.as_ref(),
        &settings,
        &ctx,
        &raw,
        PolishContext {
            vocabulary,
            instructions: instruction_layers(deps, &settings, app.as_ref(), &group),
            cursor_context: field.around.as_ref().and_then(CursorContext::for_polish),
            write_in: group.write_in.clone(),
        },
        polish_started,
        skip_polish,
    );
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    Some(Outcome::Transcript(Transcript {
        raw,
        text,
        app,
        editable: field.editable,
        fixes,
    }))
}

/// Whisper's cleaned text for `samples`. `Err` holds what ends the job
/// instead: `None` when cancelled.
pub fn transcribe(
    deps: &Deps,
    samples: &[f32],
    cancel: &AtomicBool,
    settings: &Settings,
    vocabulary: &[String],
) -> Result<String, Option<Outcome>> {
    if !samples.is_empty() && samples.iter().all(|&s| s == 0.0) && deps.desktop.microphone_denied()
    {
        return Err(Some(Outcome::Failed(Problem::MicrophoneDenied)));
    }
    if !tw_audio::vad::has_speech(samples) {
        return Err(Some(Outcome::NoSpeech));
    }
    let engine = deps
        .transcribers
        .load(settings)
        .map_err(|problem| Some(Outcome::Failed(problem)))?;
    let options = transcribe_options(settings, vocabulary);
    let audio = tw_audio::vad::trim_silence(samples);
    let transcript = match engine.transcribe(audio, &options, cancel) {
        Ok(transcript) => transcript,
        Err(SttError::Cancelled) => return Err(None),
        Err(err) => {
            tracing::warn!(%err, "transcription failed");
            return Err(Some(Outcome::Failed(Problem::Failed(err.to_string()))));
        }
    };
    tracing::info!(
        audio_ms = transcript.audio_ms,
        processing_ms = transcript.processing_ms,
        language = ?transcript.language,
        "transcribed"
    );
    let raw = tw_stt::clean_transcript(&transcript.text, true);
    if raw.is_empty() {
        return Err(Some(Outcome::NoSpeech));
    }
    Ok(raw)
}

/// The App group of `app`; Other when no app is in front.
pub fn group_of(settings: &Settings, app: Option<&AppInfo>) -> AppGroup {
    app.map_or_else(
        || groups::group_by_id(groups::OTHER_GROUP_ID, &settings.app_groups),
        |app| groups::group_for_app(app.id.as_deref(), &app.name, &settings.app_groups),
    )
}

/// The Instructions for a Dictation into `app`, which is in `group`.
pub fn instruction_layers(
    deps: &Deps,
    settings: &Settings,
    app: Option<&AppInfo>,
    group: &AppGroup,
) -> InstructionLayers {
    let app_id =
        app.and_then(|app| groups::app_id(app.id.as_deref(), &app.name, &settings.app_groups));
    deps.data.instructions.layers(&group.id, app_id.as_deref())
}

fn developer_rules(settings: &Settings, group: &AppGroup) -> bool {
    group.group_type == GroupType::Developer && settings.cleanup_level != CleanupLevel::None
}

/// Skill names for Developer groups above Cleanup level None, with the
/// Project's own when the group uses Project names.
pub fn skill_names(
    deps: &Deps,
    settings: &Settings,
    app: Option<&AppInfo>,
    group: &AppGroup,
) -> Option<Arc<[String]>> {
    if !developer_rules(settings, group) {
        return None;
    }
    let app = app.filter(|_| group.use_project_names);
    deps.desktop.skill_names(app, &settings.extra_skill_folders)
}

/// The file names of `app`'s Project when its group uses them: Developer
/// groups with "Use project file names" on, above Cleanup level None.
pub fn project_files(
    deps: &Deps,
    settings: &Settings,
    app: Option<&AppInfo>,
    group: &AppGroup,
) -> Option<Arc<[String]>> {
    let used = developer_rules(settings, group) && group.use_project_names;
    if used {
        deps.desktop.project_files(app?)
    } else {
        None
    }
}

/// Whisper options for the user's languages, biased towards the dictionary.
pub fn transcribe_options(settings: &Settings, vocabulary: &[String]) -> TranscribeOptions {
    TranscribeOptions {
        initial_prompt: tw_stt::vocabulary_prompt(vocabulary),
        ..language_options(&settings.languages)
    }
}

/// What the language model is told besides the text and the Style.
pub struct PolishContext {
    /// Dictionary words to keep as spelled.
    pub vocabulary: Vec<String>,
    pub instructions: InstructionLayers,
    /// The text around the cursor in the focused field, for this Dictation
    /// only.
    pub cursor_context: Option<CursorContext>,
    /// The group's "Write in" language, `None` for the one the user speaks.
    pub write_in: Option<String>,
}

/// Whisper's cleaned text to the text to insert: everything before Polish,
/// then Polish part by part when a language model is selected, then the
/// steps after it. A part the model fails on, or doesn't answer before
/// `skip` is set, gets the Style rules instead. Returns the text and the
/// number of fixes made.
pub fn format(
    polisher: &dyn Polisher,
    settings: &Settings,
    ctx: &PipelineContext,
    raw: &str,
    polish: PolishContext,
    polish_started: &dyn Fn(u32),
    skip: &AtomicBool,
) -> (String, u32) {
    let prepared = pipeline::prepare(raw, ctx);
    let base = PolishRequest {
        text: String::new(),
        level: ctx.level,
        style: ctx.style,
        group_type: ctx.group_type,
        vocabulary: polish.vocabulary,
        placeholders: Vec::new(),
        instructions: polish.instructions,
        cursor_context: polish.cursor_context,
        write_in: polish.write_in,
        reasoning_model: false,
    };
    let requests = prepared.requests(&base);
    let answers: Vec<Option<String>> = if !requests.is_empty() && polisher.active(settings) {
        polish_started(requests.iter().map(|r| count_words(&r.text)).sum());
        let skipped = || skip.load(Ordering::SeqCst);
        requests
            .iter()
            .map(|r| {
                let answer = (!skipped()).then(|| polisher.polish(r, skip)).flatten();
                answer.filter(|_| !skipped())
            })
            .collect()
    } else {
        Vec::new()
    };
    let done = prepared.finish(&answers, ctx);
    (done.text, done.fixes.total())
}

/// Auto-detect, one forced language, or detection among the chosen ones.
fn language_options(languages: &Languages) -> TranscribeOptions {
    match (languages.auto_detect, languages.selected.as_slice()) {
        (false, [only]) => TranscribeOptions {
            language: Some(only.clone()),
            ..TranscribeOptions::default()
        },
        (false, selected) => TranscribeOptions {
            detect_among: selected.to_vec(),
            ..TranscribeOptions::default()
        },
        (true, _) => TranscribeOptions::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_map_to_whisper_options() {
        let auto = Languages {
            auto_detect: true,
            selected: vec!["de".into()],
        };
        assert_eq!(language_options(&auto), TranscribeOptions::default());
        let one = Languages {
            auto_detect: false,
            selected: vec!["de".into()],
        };
        assert_eq!(language_options(&one).language.as_deref(), Some("de"));
        let two = Languages {
            auto_detect: false,
            selected: vec!["de".into(), "en".into()],
        };
        let options = language_options(&two);
        assert_eq!(options.language, None);
        assert_eq!(options.detect_among, vec!["de", "en"]);
    }
}
