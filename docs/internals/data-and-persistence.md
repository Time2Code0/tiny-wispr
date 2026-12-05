# Data and persistence

Everything the app stores is a plain file in one folder, the OS app data directory for the identifier `dev.time2code.tinywispr`. There is no database. Audio is never stored.

Debug builds use the identifier `dev.time2code.tinywispr.dev`, so they get their own folder, but they read and write the release folder's `models/` ([Development](../operations/development.md#next-to-the-installed-app)).

## Files

`AppPaths` (`src-tauri/src/state.rs`) names them. `Data` loads them all at startup and is shared through `AppState.data`.

| File | Type | Owner | Contents |
| --- | --- | --- | --- |
| `settings.json` | `Settings` | `SettingsStore` | All preferences, including onboarding progress |
| `history.json` | `HistoryStore` | `HistoryFile` | Entries and the stats ledger, with a `version` |
| `dictionary.json` | `Vec<DictionaryEntry>` | `JsonStore` | |
| `snippets.json` | `Vec<Snippet>` | `JsonStore` | |
| `instructions/user.md`, `instructions/groups/<id>.md`, `instructions/apps/<id>.md` | Markdown | `InstructionsFiles` | Your, group and app instructions (`InstructionsScope::file_name`, ids percent-encoded). App files are keyed by `groups::app_id`, the id the app's group lists it by (a built-in app's first id, otherwise `app_key`), so they follow the app to any group. Deleting a group must call `InstructionsFiles::remove` for its file. Restore built-in groups leaves all of them |
| `network-log.json` | `Vec<NetworkRequest>` | `JsonStore` | Every request ever made: model downloads and update checks |
| `models/whisper/`, `models/llm/` | | `Inventory` | Model files, `*.partial` for unfinished downloads, `*.importing` while copying |

Debug builds honour `TINY_WISPR_DATA_DIR` and `TINY_WISPR_MODELS_DIR` to point elsewhere, so tests and the smoke run leave the real data alone. Release builds ignore them.

When `settings.json` is missing, debug builds start from `Shortcuts::development` instead of the platform defaults, and `reset_shortcuts` and `get_default_shortcuts` return those too.

## How files are written (`store.rs`)

`JsonStore<T>` keeps the value in memory behind a mutex.

- **Load:** a missing file gives `T::default()`. A file that doesn't parse is **renamed to `<name>.json.bad`** and the default is used, so a bad edit or a version mismatch never silently destroys data. Other read errors start empty and log a warning.
- **Update:** `update(|value| …)` and `try_update` clone the value, apply the change, serialise, write, and only then replace the in-memory value. If the change returns an error or the write fails, **nothing changes in memory**.
- **Write:** `write_atomic` writes `<name>.json.tmp`, fsyncs it, and renames it over the original. A crash never leaves a half-written file.

Take the minimum from the lock: `read(|v| …)` avoids cloning a big value, and never hold a store's lock while calling something that can block.

`SettingsStore` wraps the same idea for `Settings` and applies a `SettingsPatch`. Missing fields in `settings.json` take their `Default` (every struct is `#[serde(default)]`), which is how old files survive new settings.

On load, `Settings::migrate` moves settings from older versions into their current place, and `SettingsStore::load` saves the file once when it changed anything. So far that is one migration: the four per-category `styles` from before App groups are written into the matching groups in `appGroups` (Developer tools takes Other's style, which code editors and terminals used before), unless the group already has a change. `styles` is read but never written back.

`appGroups` holds only the user's **differences** from the built-in App groups, which live in code (`tw_core::groups`):

- `groups`: the changes to a built-in group, per group id: `name`, `groupType`, `style`, `useProjectNames`, and `deleted: true` for a deleted group. Other can't be renamed or deleted.
- `custom`: the groups the user made, in full (`id`, `name`, `groupType`, `style`, `useProjectNames`), listed after the built-in groups and before Other. Ids are `group-N` from `lastCustomId`, which only goes up, so a deleted group's id and its instructions file name are never reused.
- `apps`: the apps the user placed themselves, by app key (the id trimmed, lowercased, without `.exe`), as `{ name, group }`. A built-in app is stored under the first id of its row in `BUILT_IN_APPS` and found under any of its ids. `group: "other"` means the user removed a built-in app from its group.
- `writeIn`: the "Write in" language per group id, as an ISO code from `tw_core::languages::LANGUAGES` (mirrored in `src/lib/languages.ts`), only for groups that chose one. A separate map rather than a field of `groups`, so a group's other settings and its language change independently. `update_app_group` takes `writeIn: null` to go back to the language the user speaks and rejects a code it doesn't know.

A group's `useProjectNames` is stored only when it is off. A change back to the default leaves no entry: a Style set back, "Use project file names" switched back on, a built-in app put back in its default group, or an app Tiny Wispr doesn't know moved to Other. Keeping differences rather than a copy means an update that adds an app to a built-in group reaches users who never touched it, while a placement the user made keeps winning. **Restore built-in groups** (`AppGroupChanges::restore_defaults`) drops the entries for built-in groups (their `writeIn` too) and the placements of built-in apps in built-in groups (Other included), and keeps the rest: custom groups and every placement into one, a built-in app's too. Deleting a group (`AppGroupChanges::delete_group`) moves the placements into it to Other and drops its `writeIn`; a built-in app keeps an `other` placement so it doesn't fall back to a default group, and a deleted built-in group stops catching its default apps. `delete_app_group` then removes the group's instructions file. Restore renames a custom group that has the name of a built-in group that comes back by adding " 2". Names are trimmed, non-empty, at most 40 characters (`MAX_GROUP_NAME_CHARS`) and unique ignoring case. It is all changed through `update_app_group`, `create_app_group`, `delete_app_group`, `place_app` and `restore_default_groups`, not `update_settings`. Settings from before `apps` existed load with it empty.

App icons are not stored. The app looks them up from the OS on first use and keeps them in memory per app key (`src-tauri/src/icons.rs`); the main window keeps its own copy per app id (`src/lib/icon-cache.ts`).

## Changing a stored type

1. Add fields with `#[serde(default)]` (or a struct-level `default`) so old files still load. Don't rename or remove a field without a migration.
2. For a breaking change to `history.json`, bump `FILE_VERSION` and write the migration in `tw-core/src/history.rs` where the file is loaded.
3. Mirror the type in `src/lib/ipc/types.ts` and `defaults.ts`.

## History and stats

`HistoryStore` (`tw-core/src/history.rs`) holds the entries plus a `StatsLedger`, **kept apart** so deleting entries, or never keeping them, leaves the stats intact.

- A `HistoryEntry` has `id`, `created_at`, `raw_text` (what Whisper gave), `final_text` (what was inserted), `word_count`, `app`, `duration_ms` and `language`. `was_edited()` (raw ≠ final) is what enables "Undo AI edit" in the UI.
- `push_with_fixes(entry, fixes)` counts the dictation in the ledger first, then keeps the entry only if retention allows.
- The ledger buckets activity (dictations, words, speaking time, fixes) per **UTC quarter hour**. Every UTC offset in use is a whole number of quarter hours, so local days come out exact for whatever offset the stats are read with. Per-app totals are kept separately.
- `Stats` is computed on read: current and longest streak (a streak that ended yesterday still counts until today is over), total words, words per minute (words over time spent speaking), dictations, fixes made, `daily` words for the last 26 weeks for the heatmap, and the top five apps.
- `list_history(cursor, query)` returns pages of `PAGE_SIZE` (50), newest first. The cursor is `"<created_at>:<id>"`, so paging stays stable while entries are added. `query` matches either text version and the app name.
- `apply_retention(retention, now)` deletes entries older than the limit (`Forever`, `ThirtyDays`, `OneDay`, `Never`). It runs after every history change, at startup, and when the setting changes. Neither `clear_history` nor `delete_history_entry` touches the ledger: the stats survive both. (The confirmation dialog on the Privacy page still says "Your stats start over", which isn't what the code does.)

## Network log

`network_log.rs` receives a `RequestRecord` from `tw-models` for every request (the model downloader and the updater's downloader both log through it) and appends a `NetworkRequest { url, bytes, started_at, finished_at, result, message }` (`completed`, `cancelled`, `restarted`, `failed`). The Privacy page shows it, oldest first. This is the app's proof that its only network traffic is model downloads and update checks, so **any new network use must go through `tw-models` and be logged here.**

## Not stored

- Audio. Captured samples live in memory (`Arc<[f32]>`) while a job runs and, after a cancel, until the Undo offer ends.
- Models in memory beyond the idle limits ([Models](models-and-llm.md)).
- The mock's state in the browser, apart from the mock settings in `localStorage`.
