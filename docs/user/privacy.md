# Privacy

Tiny Wispr is built so that nothing you say, and nothing you write, ever leaves your computer.

- **No account.** There is nothing to sign up for.
- **No cloud.** Transcription runs on your computer with Whisper. The optional cleanup runs a language model on your computer.
- **No telemetry.** No analytics, no crash reporting, no usage statistics.
- **No audio is saved.** Audio lives in memory while you speak and while it's transcribed, then it's dropped. The only exception is the few seconds after you cancel, so Undo can work.

## The only network requests

The app goes online for two things, and at no other time:

- **Model downloads you start.** They go to Hugging Face over HTTPS, to an address listed in the model's catalog entry.
- **Update checks.** When you click **Check for updates** under Settings → About, or once a day if you turned on **Check for updates automatically** (it's off unless you do). The check downloads a small file, `latest.json`, from the app's GitHub releases. It sends nothing about you: no ID, no settings, no usage. GitHub sees what any web request shows, your IP address and the app's version. An update is only downloaded when you click **Download**.

The app doesn't phone home in any other way.

Don't take our word for it:

- Settings → Privacy → **Network activity** lists every request the app has made: the full address, how much was transferred, when, and whether it finished, was cancelled or failed.
- The source is open, and every request goes through one place: the downloader in the `tw-models` crate.

## Where your data lives

Everything is kept in one folder:

| OS | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/dev.time2code.tinywispr` |
| Windows | `%APPDATA%\dev.time2code.tinywispr` |
| Linux | `~/.local/share/dev.time2code.tinywispr` |

| File or folder | Contains |
| --- | --- |
| `settings.json` | Your settings |
| `history.json` | Dictation history and the numbers behind your stats |
| `dictionary.json` | Your dictionary |
| `snippets.json` | Your snippets |
| `instructions/user.md` | Your instructions for the language model, as plain Markdown |
| `instructions/groups/`, `instructions/apps/` | Group and app instructions, one Markdown file per group or app |
| `network-log.json` | The network activity list |
| `models/whisper/`, `models/llm/` | Downloaded and imported models |

These are plain files. Back them up, move them, or delete them whenever you want. Deleting the folder resets the app, including the first-run setup. The files are not encrypted, so anyone who can read your user folder can read your history. If that matters, set history to **Never**.

## Your history

By default the app keeps the text of your dictations, the app each one went to, and when. It keeps both what Whisper heard and the cleaned-up result. Under Settings → Privacy you can keep it for 30 days, 24 hours, or not at all, and delete everything at once.

## The clipboard

To paste, Tiny Wispr briefly puts your text on the clipboard and restores what was there half a second later. On macOS the text is marked as concealed, which clipboard managers that follow the convention skip. With **Type it out** the clipboard isn't touched.

In apps that don't share the selected text through Accessibility, Command Mode copies the selection with the copy shortcut, reads it and puts back everything that was on the clipboard, every format included. It also puts it back if the app's copy arrives late. On macOS the copied selection is marked as concealed before the restore. The app writes the copy itself, so a clipboard manager that checks within those few milliseconds may still see it. When no text field has focus, a result that's copied for you stays on the clipboard as an ordinary entry.

## Permissions, and why

| Permission | Used for | Not used for |
| --- | --- | --- |
| Microphone | Recording while you hold your shortcut (and while the microphone test is open). | Listening at any other time. |
| Accessibility (macOS) | Noticing your shortcut, pasting, and reading the text around the cursor in the field you dictate into. | Reading anything else on your screen or in other apps. |
| Input Monitoring (macOS) | Seeing shortcut keys. | Recording what you type. The app looks only for your shortcuts. |

## The text around the cursor

For each dictation, Tiny Wispr reads the text field you're dictating into: up to about 500 characters before the cursor, any selected text, and up to about 500 characters after. When a language model is selected, the model uses it only to spell names and terms the way the text around them does, and is told never to copy it into what's pasted. It is read on your computer once per dictation, kept in memory, and dropped when the dictation ends. It is never saved in your history or anywhere else. Password fields are never read.

On macOS this uses the Accessibility permission you already gave for pasting; without it, nothing is read and the app asks for nothing. On Windows it uses UI Automation and on Linux (X11) AT-SPI. Apps that don't report their fields give no text, and dictation works as before.

## Project file names

In a Developer group (Developer tools by default) with **Use project file names** on, Tiny Wispr finds the project folder the terminal or code editor in front is working in, and reads the names of its files, never what's in them. It reads the working directories of the app's own processes, the editor's list of open folders, and, when Accessibility is already granted, the title of the focused window. It lists the files with `git ls-files` (tracked files and new ones that aren't ignored), or without Git by walking the folder, skipping hidden folders and folders like `node_modules` and `target`, up to 20,000 names. The names stay in memory, are read again after 30 seconds when you dictate, and are never saved or sent anywhere. Turn it off per group on the Style page.

## Skill folders

In a Developer group, Tiny Wispr reads the names of your skills and commands: the folder and `.md` file names in `~/.claude/skills`, `~/.claude/commands`, `~/.agents/skills`, the skill folders you added in Settings, the project's `.claude/skills` and `.claude/commands` (only with **Use project file names** on), and those of installed Claude Code plugins, which it finds in Claude Code's list of installed plugins (`~/.claude/plugins/installed_plugins.json`). From a skill's `SKILL.md` it reads only the `name:` line at the top, never the rest. The names stay in memory, are read again after 30 seconds when you dictate, and are never saved or sent anywhere.

## The frontmost app

The app also reads the name of the frontmost app, which needs no permission, to choose a writing style. That name is saved in your history entry.
