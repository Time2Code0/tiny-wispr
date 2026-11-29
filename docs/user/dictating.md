# Dictating

## Two ways to talk

**Hold to talk.** Hold the push-to-talk shortcut, speak, and let go. The text is pasted into the focused field.

**Hands-free.** For longer dictations, start it without holding anything:

- double-tap the push-to-talk shortcut (the second press within half a second), or
- press the hands-free shortcut, or
- click the pill.

Stop with the hands-free shortcut, the push-to-talk shortcut, or the stop button on the pill. Your text is then transcribed and pasted.

## Command Mode

Command Mode edits text by voice. Select some text, hold the Command Mode shortcut (`fn ⌃` on macOS), say what to change and let go:

- "make this shorter"
- "make this more formal"
- "translate this into Spanish"

The language model rewrites the selection and the result replaces it. It follows [your instructions](text-and-style.md#your-instructions), spells your dictionary words as written and writes in the style of the app you're in, unless you ask for something else. If you're already holding `fn` for push to talk, pressing `⌃` turns it into Command Mode.

With nothing selected, Command Mode writes new text at the cursor instead: put the cursor where the text should go and say what to write, such as "reply saying I can do Thursday". When no text field has focus, the result is copied instead and the pill says **Copied to clipboard**, so you can paste it where you want.

Command Mode needs a language model. Without one the shortcut only shows **Command Mode needs a language model** with a button to the Models page, and the microphone stays off.

Most native text fields share the selected text with Tiny Wispr through Accessibility. Where an app doesn't (Electron apps, terminals, Google Docs), Tiny Wispr presses the copy shortcut for you, reads the selection and puts your clipboard back as it was, the same way pasting does. If the copy brings back nothing, the result goes in at the cursor. Some editors, such as VS Code, copy the whole line when nothing is selected, so there the command works on that line.

While the pill says **Editing**, `Esc` cancels the command and leaves your text as it was. The command has the same time limit as Polish; when it runs out, nothing is changed and the pill says **Command took too long**. A command isn't added to your history.

## Default shortcuts

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Push to talk | `fn` (`⌃⌥` without an Fn key) | `Ctrl+Win` / `Ctrl+Super` |
| Hands-free | `fn Space` | `Ctrl+Win+Space` |
| Cancel | `Esc` | `Esc` |
| Paste last transcript | `⌃⌘V` | `Alt+Shift+Z` |
| Command Mode | `fn ⌃` | `Ctrl+Win+Alt` / `Ctrl+Super+Alt` |

Change any of them under Settings → General. See [Settings](settings.md#shortcuts) for the rules a shortcut must follow.

## What the pill shows

The pill is a small capsule at the bottom centre of the screen the mouse is on. It's always dark, never takes focus, and doesn't appear in the Dock or the app switcher.

| State | What you see |
| --- | --- |
| Idle | A tiny, quiet capsule. Hover over it for a hint with your shortcut. Clicks outside its shape go to the app underneath. |
| Listening (holding) | Bars that rise and fall with your voice. |
| Listening (hands-free) | A cancel button on the left, the bars, a stop button on the right. |
| Processing | "Transcribing", then "Polishing" if a language model is cleaning up the text, or "Editing" for a Command Mode command. |
| Notice | A small card above the pill that goes away by itself. |
| Landing notice | After a paste, the icon of the app that got your text, with a check, for about 1.5 seconds. Screen readers hear "Pasted into" and the app's name. |

Right-click the idle pill for **Hide for 1 hour**, **Change microphone** and **Settings**. Under Settings → System you can have the pill appear only while you dictate.

## Cancelling and undoing

Press `Esc`, or the pill's cancel button, to throw away what you said. The pill shows **Dictation cancelled** with an **Undo** button for a few seconds. Undo transcribes the discarded audio and pastes it, as if you had finished normally.

While the pill says **Polishing**, `Esc` doesn't throw anything away: it stops waiting for the language model and pastes your text right away, cleaned up by the fixed rules instead.

Polish has a time limit of 20 seconds, plus 10 seconds for every 100 words beyond the first 100, so a long dictation on a slow computer still gets polished. If the language model takes longer, your text is pasted without Polish and the pill says so.

Some things cancel silently:

- A press shorter than half a second. A single quick tap does nothing, which also leaves room for a double-tap.
- Pressing another shortcut that includes your push-to-talk modifiers, within the first second. For example `fn` held for `fn+F` is not a dictation.

## Notices

| Notice | Meaning |
| --- | --- |
| The app's icon with a check | The Landing notice: your text was pasted into that app. Turn it off under Settings → System. |
| Copied to clipboard | No text field had focus, so your text was copied instead of pasted. Paste it where you want it. Shows even with the Landing notice off. |
| Dictation cancelled · Undo | You cancelled. Undo pastes it anyway. |
| Didn't catch that | No speech was detected, so nothing was pasted. |
| No microphone found | Plug one in, or pick one in Settings. |
| Still processing your last dictation | Wait a moment: presses are ignored until the last dictation is done. |
| Polish took too long. Pasted without it. | The language model ran out of time, so your text was pasted cleaned up by the fixed rules only. |
| Command cancelled | You pressed `Esc` during Command Mode. Nothing was changed. |
| Command took too long | The language model ran out of time on a command, so nothing was changed. |
| Command Mode needs a language model · Open models | Download a language model on the Models page to use Command Mode. |
| Couldn't paste. Press ⌃⌘V to paste it | The text couldn't be inserted. Your paste-last shortcut puts it in. |
| Download a voice model to start · Open settings | No voice model is installed. |
| The 19-minute warning | A session stops at 20 minutes. What you said is transcribed, not lost. |

## Paste last transcript

The paste-last shortcut (also in the menu bar icon's menu) pastes your most recent dictation, or the result of your last command, again, into whatever app has focus. Useful when the paste failed or landed in the wrong window.

## Where the words go

Tiny Wispr pastes by putting the text on the clipboard, sending the paste keystroke, and restoring your previous clipboard half a second later. On macOS the text is marked as concealed so clipboard managers skip it. If an app blocks pasting, switch to **Type it out** under Settings → System.

When the app says for sure that nothing that takes text has focus (a button, a list, the desktop), Tiny Wispr copies the text instead, leaves it on the clipboard and shows **Copied to clipboard**. When the app doesn't say, it pastes as usual. This applies to Command Mode results too. On Linux apps never report this, so Tiny Wispr always pastes there.

The app that had focus when you finished decides the writing style: see [Text, styles, dictionary and snippets](text-and-style.md).

## History and stats

Every dictation is saved on your computer (you can change that under Settings → Privacy). Home lists them by day with the time and the app they went to. Hover a row for:

- **Copy**
- **Undo AI edit / Redo AI edit**, when cleanup changed the text, to see what Whisper actually heard
- **Delete**

Search finds words in either version of the text, or the app name. The numbers above the list are your streak, total words, words per minute, dictations and fixes made (fillers removed and dictionary corrections), with a heatmap of the last 26 weeks. Deleting history, one entry or all of it, doesn't change these numbers: they're kept apart from the entries.
