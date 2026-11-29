import type {
  AppGroupUpdate,
  AppRef,
  Backend,
  DictationMode,
  DictionaryEntryInput,
  EventName,
  Events,
  GroupType,
  Hotkey,
  HotkeyAction,
  InstructionsScope,
  MainRoute,
  ModelKind,
  PermissionKind,
  PillRect,
  SettingsPatch,
  SnippetInput,
  Unsubscribe,
  WritingStyle,
} from "./types";

import { detectPlatform } from "@/lib/hotkey";

import { createMockBackend } from "./mock";
import { MOCK_APP_FILE } from "./mock-app-sources";
import { createTauriBackend } from "./tauri";

export type * from "./types";

/** True inside the Tauri app; false in a plain browser (`pnpm dev`). */
export const isTauri =
  typeof window !== "undefined" && window.__TAURI_INTERNALS__ !== undefined;

export const backend: Backend = isTauri
  ? createTauriBackend()
  : createMockBackend();

// ── commands ─────────────────────────────────────────────────────────────

// settings
export const getSettings = () => backend.invoke("get_settings", undefined);
export const updateSettings = (patch: SettingsPatch) =>
  backend.invoke("update_settings", { patch });
export const resetShortcuts = () =>
  backend.invoke("reset_shortcuts", undefined);
export const getDefaultShortcuts = () =>
  backend.invoke("get_default_shortcuts", undefined);

// hotkeys
export const validateHotkey = (action: HotkeyAction, hotkey: Hotkey) =>
  backend.invoke("validate_hotkey", { action, hotkey });
export const startHotkeyCapture = () =>
  backend.invoke("start_hotkey_capture", undefined);
export const stopHotkeyCapture = () =>
  backend.invoke("stop_hotkey_capture", undefined);
/** Whether the global shortcut listener runs, and why not. */
export const getListenerStatus = () =>
  backend.invoke("get_listener_status", undefined);

// permissions
export const getPermissions = () =>
  backend.invoke("get_permissions", undefined);
export const requestPermission = (kind: PermissionKind) =>
  backend.invoke("request_permission", { kind });
export const openPermissionSettings = (kind: PermissionKind) =>
  backend.invoke("open_permission_settings", { kind });

// microphone
export const listMicrophones = () =>
  backend.invoke("list_microphones", undefined);
export const startMicTest = () => backend.invoke("start_mic_test", undefined);
export const stopMicTest = () => backend.invoke("stop_mic_test", undefined);

// models
export const listModels = () => backend.invoke("list_models", undefined);
export const downloadModel = (id: string) =>
  backend.invoke("download_model", { id });
export const cancelDownload = (id: string) =>
  backend.invoke("cancel_download", { id });
export const deleteModel = (id: string) =>
  backend.invoke("delete_model", { id });
export const importModel = (path: string, kind: ModelKind) =>
  backend.invoke("import_model", { kind, path });
/**
 * Opens the system file picker for a model file of `kind`; `null` when the
 * person cancels. Only inside the app: the browser mock has no file picker.
 */
export async function pickModelFile(kind: ModelKind): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  return open({
    directory: false,
    filters: [
      kind === "voice"
        ? { extensions: ["bin"], name: "Voice model" }
        : { extensions: ["gguf"], name: "Language model" },
    ],
    multiple: false,
    title: "Import a model file",
  });
}
/**
 * Opens the system folder picker for a skill folder; `null` when the person
 * cancels. The browser mock has no picker and returns a sample folder.
 */
export async function pickSkillFolder(): Promise<string | null> {
  if (!isTauri) {
    return "/Users/amelia/team-skills";
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  return open({
    directory: true,
    multiple: false,
    title: "Add a skill folder",
  });
}
export const getHardwareInfo = () =>
  backend.invoke("get_hardware_info", undefined);
export const getRecommendation = () =>
  backend.invoke("get_recommendation", undefined);

// dictation
export const startDictation = (mode: DictationMode) =>
  backend.invoke("start_dictation", { mode });
export const stopDictation = () => backend.invoke("stop_dictation", undefined);
export const cancelDictation = () =>
  backend.invoke("cancel_dictation", undefined);
export const undoCancel = () => backend.invoke("undo_cancel", undefined);
export const pasteLastTranscript = () =>
  backend.invoke("paste_last_transcript", undefined);
export const copyLastTranscript = () =>
  backend.invoke("copy_last_transcript", undefined);
export const getDictationState = () =>
  backend.invoke("get_dictation_state", undefined);

// file transcription
/** What `transcribe_file` accepts (`tw_audio::decode::SUPPORTED_EXTENSIONS`). */
export const AUDIO_FILE_EXTENSIONS = [
  "wav",
  "mp3",
  "m4a",
  "aac",
  "mp4",
  "mov",
  "flac",
  "ogg",
  "oga",
] as const;
export const transcribeFile = (path: string) =>
  backend.invoke("transcribe_file", { path });
export const cancelFileTranscription = (jobId: string) =>
  backend.invoke("cancel_file_transcription", { jobId });
export const getFileTranscription = () =>
  backend.invoke("get_file_transcription", undefined);
export const saveFileTranscript = (text: string, fileName: string) =>
  backend.invoke("save_file_transcript", { fileName, text });
/**
 * Opens the system file picker for an audio or video file; `null` when the
 * person cancels. Only inside the app: the browser mock has no file picker.
 */
export async function pickAudioFile(): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  return open({
    directory: false,
    filters: [{ extensions: [...AUDIO_FILE_EXTENSIONS], name: "Audio" }],
    multiple: false,
    title: "Transcribe a file",
  });
}

// history
export const listHistory = (
  query: string | null = null,
  cursor: string | null = null
) => backend.invoke("list_history", { cursor, query });
export const deleteHistoryEntry = (id: string) =>
  backend.invoke("delete_history_entry", { id });
export const clearHistory = () => backend.invoke("clear_history", undefined);
export const getStats = () => backend.invoke("get_stats", undefined);

// dictionary and snippets
export const listDictionary = () =>
  backend.invoke("list_dictionary", undefined);
export const upsertDictionaryEntry = (entry: DictionaryEntryInput) =>
  backend.invoke("upsert_dictionary_entry", { entry });
export const deleteDictionaryEntry = (id: string) =>
  backend.invoke("delete_dictionary_entry", { id });
export const listSnippets = () => backend.invoke("list_snippets", undefined);
export const upsertSnippet = (snippet: SnippetInput) =>
  backend.invoke("upsert_snippet", { snippet });
export const deleteSnippet = (id: string) =>
  backend.invoke("delete_snippet", { id });
export const testPolish = (text: string, groupId: string | null = null) =>
  backend.invoke("test_polish", { groupId, text });

// instructions
export const getInstructions = (scope: InstructionsScope) =>
  backend.invoke("get_instructions", { scope });
export const setInstructions = (scope: InstructionsScope, text: string) =>
  backend.invoke("set_instructions", { scope, text });
export const listAppInstructions = () =>
  backend.invoke("list_app_instructions", undefined);

// app groups
export const listAppGroups = () => backend.invoke("list_app_groups", undefined);
export const createAppGroup = (
  name: string,
  groupType: GroupType,
  style: WritingStyle
) => backend.invoke("create_app_group", { groupType, name, style });
export const deleteAppGroup = (id: string) =>
  backend.invoke("delete_app_group", { id });
export const updateAppGroup = (id: string, update: AppGroupUpdate) =>
  backend.invoke("update_app_group", { id, update });
export const placeApp = (app: AppRef, groupId: string) =>
  backend.invoke("place_app", { app, groupId });
export const restoreDefaultGroups = () =>
  backend.invoke("restore_default_groups", undefined);
export const listRecentApps = () =>
  backend.invoke("list_recent_apps", undefined);
export const appIcon = (appId: string) => backend.invoke("app_icon", { appId });
export const listOpenApps = () => backend.invoke("list_open_apps", undefined);
export const readAppFile = (path: string) =>
  backend.invoke("read_app_file", { path });
/**
 * Opens the system file picker for an app file; `null` when the person
 * cancels. The browser mock has no picker and returns a sample app.
 */
export async function pickAppFile(): Promise<string | null> {
  if (!isTauri) {
    return MOCK_APP_FILE;
  }
  const platform = detectPlatform();
  const { open } = await import("@tauri-apps/plugin-dialog");
  return open({
    defaultPath: platform === "macos" ? "/Applications" : undefined,
    directory: false,
    // Linux apps are `.desktop` entries or executables without an extension.
    filters:
      platform === "linux"
        ? []
        : [
            {
              extensions: [platform === "macos" ? "app" : "exe"],
              name: "App",
            },
          ],
    multiple: false,
    title: "Choose an app",
  });
}

// app and windows
export const completeOnboarding = () =>
  backend.invoke("complete_onboarding", undefined);
export const openMainWindow = (route: MainRoute | null = null) =>
  backend.invoke("open_main_window", { route });
export const hidePillFor = (minutes: number) =>
  backend.invoke("hide_pill_for", { minutes });
export const setPillHitRegions = (rects: PillRect[]) =>
  backend.invoke("set_pill_hit_regions", { rects });
// updates
export const getUpdateState = () =>
  backend.invoke("get_update_state", undefined);
export const checkForUpdates = () =>
  backend.invoke("check_for_updates", undefined);
export const downloadUpdate = () =>
  backend.invoke("download_update", undefined);
export const installUpdate = () => backend.invoke("install_update", undefined);

/** Every request the app has made, oldest first. */
export const listNetworkLog = () =>
  backend.invoke("list_network_log", undefined);

// ── events ───────────────────────────────────────────────────────────────

/** Subscribes to an event; returns the unsubscribe function. */
export function on<E extends EventName>(
  event: E,
  handler: (payload: Events[E]) => void
): Unsubscribe {
  return backend.listen(event, handler);
}

type Handler<E extends EventName> = (payload: Events[E]) => void;

export const onDictationState = (handler: Handler<"dictation:state">) =>
  on("dictation:state", handler);
export const onAudioLevel = (handler: Handler<"audio:level">) =>
  on("audio:level", handler);
export const onModelsProgress = (handler: Handler<"models:progress">) =>
  on("models:progress", handler);
export const onModelsChanged = (handler: Handler<"models:changed">) =>
  on("models:changed", handler);
export const onSettingsChanged = (handler: Handler<"settings:changed">) =>
  on("settings:changed", handler);
export const onPermissionsChanged = (handler: Handler<"permissions:changed">) =>
  on("permissions:changed", handler);
export const onHistoryChanged = (handler: Handler<"history:changed">) =>
  on("history:changed", handler);
export const onFilesProgress = (handler: Handler<"files:progress">) =>
  on("files:progress", handler);
export const onHotkeyCaptured = (handler: Handler<"hotkey:captured">) =>
  on("hotkey:captured", handler);
export const onListenerStatus = (handler: Handler<"listener:status">) =>
  on("listener:status", handler);
export const onUpdateState = (handler: Handler<"updates:state">) =>
  on("updates:state", handler);
export const onNavigate = (handler: Handler<"window:navigate">) =>
  on("window:navigate", handler);
