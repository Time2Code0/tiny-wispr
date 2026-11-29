# OS integration

`crates/tw-os` is everything that talks to the operating system on behalf of dictation: the global key listener, text insertion, permissions, the frontmost app, the focused field and launch at login. One API per concern, with a `macos/`, `windows/` and `linux/` implementation behind `cfg`.

Two rules from the crate's docs:

- **Nothing here may trigger an OS permission prompt unless the user asked for it.** `permissions::status` and `permissions::all` only read. `permissions::request` is the one function that prompts, and only a click handler may call it.
- **macOS is the primary target.** Windows and Linux (X11) are implemented, but must at least never break the macOS build, and are less exercised. Check before relying on them for a feature.

## Platform status

| Capability | macOS | Windows | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| Global keys | CGEventTap ×2 | `WH_KEYBOARD_LL` hook | XInput2 raw events + passive grabs | Not possible (`Unsupported`) |
| Insert (paste, type) | Pasteboard + posted key events | Win32 clipboard + `SendInput` | `arboard` + XTEST | Not possible (`Unsupported`) |
| Frontmost app | NSWorkspace | Foreground window exe | `_NET_ACTIVE_WINDOW`, `WM_CLASS` | `None` |
| Focused field | Accessibility (only when already granted) | UI Automation | AT-SPI | Unknown |
| Project | libproc working directories, editor `storage.json`, window title (Accessibility, only when granted) | `None` | `None` | `None` |
| Skill names | Folder and file names, `SKILL.md` front matter, installed plugin list | Same | Same | Same |
| Permissions | Microphone, Accessibility, Input Monitoring | None (microphone toggle in settings) | None | None |
| Launch at login | `SMAppService.mainApp` (needs a bundled `.app`) | `Run` registry key | XDG autostart entry | same |

On Wayland the app still works from the pill: click it to start hands-free, click stop. `ListenerState::Unsupported` tells the UI, which explains it in a banner.

## Keys (`keys/`)

```text
KeyListener::start(callback)  →  callback(ListenerEvent::{Key, Health, Interrupted})
KeyListener::set_swallowed(combos)   hide these combos from the focused app
KeyListener::set_capture(bool)       report and hide every key (the shortcut recorder)
```

A `KeyEvent` is one transition with the full modifier and key set held at that moment, including modifier-only transitions and `fn` on macOS. Left and right modifiers are merged: a modifier is down when its first side goes down and up when its last side comes up. The callback runs on the listener's thread inside the OS hook: **return quickly** (send to a channel), or the OS disables the hook. The app sends to the runtime's `Msg` channel.

Shared pieces:

- `keys/codes.rs`: scan codes ↔ the W3C `KeyboardEvent.code` names that `tw-core::KeyCode` uses. Shortcuts are physical and layout-independent.
- `keys/engine.rs`: the platform-independent part: tracks what's held, decides what to swallow, and keeps menu-mask bookkeeping.
- Every event the crate posts itself is marked (`SYNTHETIC_EVENT_MARKER` on macOS, `dwExtraInfo` on Windows) so the listener lets its own paste keystrokes pass unreported.

**macOS details.**

- Two taps on one run-loop thread: key presses go through an *active* tap so swallowed combos can be dropped, while modifier changes go through a tap that only listens, unless `fn` is bound on its own. An active tap on flags-changed events, even one that returns them unchanged, breaks Finder's Option-key menu alternates.
- Modifier-only bindings are never swallowed, but their system action is suppressed: a bare `fn`/Globe press on macOS (applied within half a second), the Start menu and menu bar on Windows.
- `ListenerHealth::SecureInput`: Secure Event Input is on (a password field, or a terminal's Secure Keyboard Entry). Key presses are hidden from every app; modifier changes still arrive. `PermissionRevoked`: the permission the listener started with was taken away.
- `ListenerEvent::Interrupted`: macOS disables a slow tap. The listener re-enables itself and reports releases for keys let go meanwhile; presses in the gap are lost.
- Accessibility covers the active tap *and* posting keystrokes. Input Monitoring alone allows an observe-only listener that cannot swallow or insert.

**Lifecycle in the app** (`src-tauri/src/listener.rs`): the `tw-permissions` thread polls `permissions::all()` (2 s while something is missing, 10 s once all is granted so a revocation is noticed), emits `permissions:changed`, and starts the listener when its permission is there and restarts it if it stopped. Health is mapped to `ListenerState` (`starting`, `waitingForPermission`, `running`, `secureInput`, `unsupported`, `failed`) and sent as `listener:status`.

## Insertion (`insert.rs`)

`insert::insert(text, &InsertOptions)` puts text in the focused field. It **blocks**: call it off the runtime thread (the runtime does). It fails with `PermissionMissing(Accessibility)` on macOS without the permission, and `Unsupported` on Wayland, and never prompts.

Paste method:

1. Wait up to `MODIFIER_RELEASE_TIMEOUT_MS` (1 s) for the dictation hotkey's modifiers to be let go. Otherwise `⌃⌘V` would arrive with `fn` still down.
2. Save the clipboard. Write the text. On macOS add the `org.nspasteboard.ConcealedType` and `TransientType` markers so clipboard managers skip it.
3. Post the paste keystroke. On macOS the "V" key code is looked up from the *current keyboard layout* (`refresh_keyboard_layout()` at startup), so Dvorak and AZERTY work.
4. Restore the previous clipboard after `CLIPBOARD_RESTORE_MS` (500 ms) on a background thread, if `restore_clipboard` is on.

Type method: send the text as keystrokes. macOS Quartz keeps at most 20 UTF-16 units of a keyboard event's string, so text is chunked (`MAX_UNICODE_UNITS`), and shortcut events are spaced 15 ms apart because remote desktop and VM clients read a burst posted in one instant as the bare key.

Terminal-safe paste (`terminal_safe`): when `InsertOptions::terminal` is set, trailing whitespace and line breaks are trimmed so a paste never runs a command, and text with a line break or over `TERMINAL_TYPING_MAX_CHARS` (100) characters uses the paste method even when the user chose typing. The terminal wraps a paste in bracketed-paste markers itself when the shell or agent CLI asked for them, so the text arrives as one block; markers inside the text would not help, since terminals strip escape characters from pasted text. The runtime sets `terminal` when the frontmost app at insertion time is a known terminal (`tw_core::groups::is_terminal`, from the built-in app table, whatever group the user put it in) or is in a Developer group (`tw_core::groups::needs_terminal_safe_paste`).

If insertion fails, the machine raises the "Couldn't paste. Press ⌃⌘V" notice and keeps the text for paste-last.

Copy fallback (`insert::read_selection()`, Command Mode's selection where the focused-field API has none): wait for the modifiers like paste, snapshot the clipboard, post the copy keystroke (the layout's "C" key) and run the shared `copy_selection_with` with `CopyTimings::default()`:

1. Wait up to 300 ms for the change count to move, then up to 100 ms for text to appear (some apps clear first and write a moment later).
2. Rewrite the copied text with the clipboard-manager markers (`write_text(text, transient: true)`), then restore the snapshot: every item and representation, as for paste.
3. Nothing copied in time: the clipboard is untouched and the result is `None`. A watcher thread restores the snapshot if the copy lands within another 1.5 s, unless a paste has taken over the clipboard since (the shared `PendingRestore` generation moved).
4. When a paste's restore is still pending and the clipboard still holds that paste's transcript, its original is claimed and is what comes back. The paste's own restore then does nothing.

It never prompts. Without Accessibility on macOS it fails with `PermissionMissing`. On Linux the change count is a hash of the text, so copying the same text as before reads as nothing copied. The app writes the copy, so the markers only arrive after it does.

## Permissions (`permissions.rs`)

`status(kind)`, `all()`, `request(kind)` and `open_settings(kind)`. The types (`PermissionKind`, `PermissionStatus`, `Permissions { microphone, accessibility, input_monitoring }`) are in `tw-core`.

`request` returns at once; poll `status` for the answer. macOS only prompts the first time: afterwards the UI offers `open_settings`, which deep-links to the System Settings pane (`macos_settings_url`). Where a permission doesn't exist (Windows, Linux) it reads as granted.

The microphone is checked separately in the pipeline: if the samples are all zeros and `Desktop::microphone_denied()` is true the dictation fails with `MicrophoneDenied` ("Microphone access is off") rather than "Didn't catch that".

## Frontmost app (`apps.rs`)

`apps::frontmost()` returns `AppInfo { name, id }`: the id is the macOS bundle id, the Windows exe name or the X11 `WM_CLASS`. It needs no permission. Which App group the app belongs to is decided in `tw_core::groups` (`group_for_app`), from the built-in app table there and the user's settings, so the OS crate knows nothing about groups.

`apps::running()` lists the apps that are open now as `AppRef { id, name }`, each once (by `app_key`) and sorted by name, without Tiny Wispr itself. No permission: on macOS the `NSWorkspace` running applications with the regular activation policy (a Dock icon); on Windows the exe of each visible, unowned, titled top-level window that isn't a tool window; on X11 the `WM_CLASS` of each window in the root's `_NET_CLIENT_LIST`. Wayland returns `OsError::Unsupported`, and `list_open_apps` turns that into `null` so the Style page hides the source.

`apps::from_file(path)` reads the app in an app file the user chose, the same way on every platform (`apps/file.rs`): a `.app` bundle's `CFBundleIdentifier` from `Contents/Info.plist` (XML or binary), named by `CFBundleDisplayName`, `CFBundleName` or the file name; an `.exe` by its file name; a `.desktop` entry by its `StartupWMClass`, else the program its `Exec=` runs (skipping `env` and variables; Flatpak entries go by the file name), named by `Name=`; any other file with an execute bit by its file name. Anything else is `OsError::NotAnApp`, an `invalidInput` error. The picker opens only when the user clicks **Choose an app file…**.

`icons::app_icon_png(id)` returns an app's icon as PNG, with no permission. Groups list a built-in app by its first id, often a macOS bundle id, so on Windows and Linux each of the app's ids (`groups::all_ids`) is tried in turn: on macOS from the bundle `NSWorkspace` finds for the bundle id, drawn at 64 points; on Linux from the `Icon=` key of the `.desktop` entry named after the `WM_CLASS` or naming it in `StartupWMClass`, as a PNG from the hicolor theme or `pixmaps` (SVG icons aren't read). on Windows from the first icon in the `.exe` the id names (`.exe` added when missing), found as a running process's program file, then under the `App Paths` registry key (current user, then machine), then on `PATH`, extracted at 64 pixels with `SHDefExtractIconW` and encoded with the `png` crate (an icon without alpha takes it from its mask). With no icon found the Style page shows a plain tile.

To teach Tiny Wispr a new app, add it to `BUILT_IN_APPS` in `crates/tw-core/src/groups.rs` with its display name and its ids on every platform (lowercased), and a case to the resolution table test.

## Focused field (`focus.rs`)

`focus::focused_field()` returns a `tw_core::FocusedField`: `editable` (`Yes`, `No` or `Unknown`) and `around`, a `CursorContext` with the text before the cursor, the selection and the text after. `before` and `after` keep the 500 characters nearest the cursor (`CONTEXT_CHARS`); the selection is kept up to 20,000 characters (`MAX_SELECTION_CHARS`) for Command Mode, and Polish sees only its first 500 (`CursorContext::for_polish`). `around` is `None` when the app doesn't expose the field's text; with `Some`, an empty selection means nothing is selected. Each OS call has a 250 ms timeout, so a hung app can't stall a dictation for long.

It never prompts and is never stored. The dictation runtime reads it once per Dictation (`Desktop::focused_field`), after transcription, next to the frontmost app, and drops it when the Dictation ends. It is not written to history or any file.

| | macOS | Windows | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| How | The system-wide `AXFocusedUIElement`, its `AXRole`, `AXSelectedTextRange`, then `AXStringForRange` (or the whole `AXValue` up to 200,000 UTF-16 units) | `IUIAutomation::GetFocusedElement`, its control type and `TextPattern` selection, with ranges moved 500 characters each way | The AT-SPI bus: the focused element inside the active window, found by walking the tree (at most 3,000 elements or 300 ms), and its `Text` interface | Not read |
| Yes | Text field, text area, combo box, search field | Edit, document or combo box, unless read-only | The element has the editable state | |
| No | Buttons, checkboxes, menus, sliders, lists, tables and similar controls without a text range | Buttons, checkboxes, menu items, list and tree items, tabs, links, images, sliders | Never: terminals and canvases often lack the editable state | |
| Unknown | No Accessibility grant, no focused element, or any other role (a web area, a group) | Any other control type (Electron apps often report a pane) | Anything else, or no AT-SPI bus | Always |
| Password fields | `AXSecureTextField`: `Yes`, text not read | `IsPassword`: `Yes`, text not read | Password role: `Yes`, text not read | |

"No" is reported only where typing clearly can't land, so an app that describes its fields oddly still gets the paste. macOS checks `AXIsProcessTrusted()` first and answers unknown without the grant, which never shows the system dialog. Apps that don't implement the accessibility APIs (some Electron apps until a screen reader turns them on, games, many terminals on Windows) answer unknown or give no text.

Not exercised live yet: the readers were tested through their pure parts and the runtime's stand-in. Windows and Linux are checked by `cargo clippy --target`.

## Skill names (`skills.rs`)

`skills::folders(home, project, extra)` lists the folders, in order: the Project's `.claude/skills` and `.claude/commands`, the extra folders from Settings, `~/.claude/skills`, `~/.claude/commands`, `~/.agents/skills`, then `skills` and `commands` under each `installPath` in `~/.claude/plugins/installed_plugins.json` (both the old one-object and the new per-scope-array entries). Marketplace folders are never walked, so plugins that aren't installed are left out. `skills::names_in(folders)` reads one level of each folder: a folder is a skill (named by the `name:` in its `SKILL.md` front matter when there is one, reading at most 4 KiB), a `.md` file is a command; hidden entries are skipped, each name is kept once, at most `MAX_SKILLS` (2,000). `skills::Skills` caches per (Project, extra folders) and reads on its own thread, like `Projects`: fresh for 30 seconds, and until a Project's names are read it answers with the names without the Project. The runtime asks at capture start and before transcription (`Desktop::skill_names`); the Project comes from `Projects::root`, only when the group uses Project names.

## Project (`project.rs`)

`project::find(app)` returns the Project folder of a terminal or VS Code-family editor in front, or `None`. On macOS (`macos/project.rs`) it lists every process (`proc_listallpids`, `PROC_PIDTBSDINFO` for the parent), takes the processes under the app (for iTerm2 also under its `iTermServer` processes, which aren't its children), reads each one's working directory (`PROC_PIDVNODEPATHINFO`; no permission for this user's processes) and maps each to its Project with `root_for`: the nearest folder with a `.git`, else the folder itself, never the home folder, a folder above it or `/`. Then:

- Terminals (`groups::is_terminal`): `pick` uses a path in the focused window's title if there is one, else the candidates whose folder name is a word in the title, else the only candidate. Several left means no Project.
- VS Code, Insiders, Cursor and Windsurf: the folder name from the title (`editor_folder_name`, the part after the last " — "), matched against the candidates' names, else against the folders in `~/Library/Application Support/<editor>/User/globalStorage/storage.json` (`editor_folders`).
- Everything else, T3 Code included, has no Project: T3 Code runs agents in many worktrees and doesn't expose the open one.

The window title comes from `AXFocusedWindow` → `AXTitle` with a 250 ms timeout, only when `AXIsProcessTrusted()`; without the grant the title is unknown and nothing prompts. Windows and Linux return `None` for now.

`project::file_names(root)` lists the files relative to the root, `/` between folders, never opening one: `git ls-files -z --cached --others --exclude-standard` when there's a `.git` (2 s timeout), else a walk that skips hidden folders and `SKIPPED` (`node_modules`, `target`, `dist` …), at most 12 folders deep. Both stop at `MAX_FILES` (20,000).

`project::Projects` caches both and does the work on its own thread: `files(app)` returns the names from the app's last lookup at once and starts a new one (one at a time). A Project's names are read again when they are older than 30 seconds. The runtime calls it when capture starts, so the first lookup runs while the user speaks, and again before transcription (`Desktop::project_files`).

Exercised live: reading a child process's working directory and the Git and walk listings, in the crate's tests. Not exercised live: the window title and real terminal and editor processes, which need Accessibility and those apps in front.

## Launch at login (`autostart.rs`)

`set_enabled(bool)` / `is_enabled()`. On macOS `SMAppService.mainApp` registers the *bundle*, so enabling it from a plain `cargo run` binary fails; test it with `pnpm app:mac`. `is_enabled` reports false while the login item awaits approval in System Settings; when `set_enabled(true)` leaves it awaiting approval, it opens Login Items in System Settings and returns an error asking the user to allow it. Turning it off when nothing is registered is a no-op.

The app treats the OS as the source of truth: at startup `sync_launch_at_login` writes the login item's state into `settings.launchAtLogin`, and `update_settings` compares a requested change with `is_enabled()` rather than the saved value, since the user can add or remove the item in System Settings.

## FFI and `unsafe`

The workspace denies `unsafe_op_in_unsafe_fn`. macOS FFI is gathered in `macos/ffi.rs`. Keep `unsafe` blocks small, with the invariant stated next to them, and keep raw OS types out of the public API: the crate's boundary is the types in `tw-core`.

## Adding a platform feature

1. Define the API in the shared file (`insert.rs`, `apps.rs`…) and a `platform::` function for each OS.
2. Implement macOS. For Windows and Linux either implement it or return `OsError::Unsupported`; a missing implementation must not stop the crate compiling.
3. Test the platform-independent part (`keys/engine.rs`, `insert.rs` option handling) with unit tests that need no OS.
4. Never prompt. If a feature needs a permission, add it to `PermissionKind` and the onboarding step instead.
