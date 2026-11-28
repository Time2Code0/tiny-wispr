# Text, styles, dictionary and snippets

Whisper's output goes through a few steps before it's pasted. Everything runs on your computer.

```text
speech → Whisper → spoken punctuation → fillers → (language model) → dictionary → snippets → app group's style → pasted text
```

The first three steps below are about cleanup. The last three are yours to configure.

## Cleanup level

Pick a level on the Style page.

| Level | What it does |
| --- | --- |
| **None** | The raw transcript. Only your dictionary and snippets still apply. |
| **Light** (default) | Turns spoken punctuation into symbols and removes fillers and stutters. With a language model, also fixes grammar, drops false starts, keeps only the correction when you correct yourself, and formats spoken lists. |
| **Medium** | Everything in Light, and with a language model also rewords for clarity and concision. |

Without a language model, Light and Medium behave the same: only the rule-based steps run. The language model is optional, and set up on the [Models](models.md) page.

The model is skipped when it wouldn't help: one- and two-word dictations, short sentences that already read cleanly, and very long dictations (over 500 words, which would take too long). If it fails, or returns text that doesn't look like what you said (new words, a much shorter or longer text, an answer instead of your words), the rule-based text is pasted instead.

### Spoken punctuation

Say the punctuation and it's typed:

| Say | Get |
| --- | --- |
| "period", "full stop" | `.` |
| "comma" | `,` |
| "question mark" | `?` |
| "exclamation point", "exclamation mark" | `!` |
| "colon", "semicolon" | `:` `;` |
| "em dash" | `—` |
| "new line", "next line", "line break" | a line break |
| "new paragraph", "skip a line" | a blank line |

The app tries not to act when you're talking about punctuation rather than dictating it: "remove the comma", "a period of time" and "trial period" stay as words.

### Fillers

"Um", "uh", "hmm" and stuttered words ("the the") are removed. The app is cautious: "uh huh" is an answer and stays, and a word like "that that" stays because it can be correct.

## App groups and styles

Tiny Wispr looks at the app you were in when you finished speaking, finds its **app group**, and writes in that group's style.

| App group | Group type | Apps |
| --- | --- | --- |
| Personal messages | Messages | Messages, WhatsApp, Telegram, Signal, Discord and similar |
| Work messages | Messages | Slack, Teams, Zoom, Mattermost and similar |
| Email | Email | Mail, Outlook, Spark, Superhuman and similar |
| Developer tools | Developer | VS Code, Cursor, Zed, Xcode, JetBrains IDEs, Terminal, iTerm2, Ghostty and similar |
| Other | Writing | Every app that isn't in another group: notes, documents, browsers |

An app is found by its id (the macOS bundle id, the Windows exe name or the Linux window class), then by its name. Tiny Wispr uses the group you put the app in yourself, then the group it's in by default, then Other. An app is in one group at a time.

The **group type** decides the built-in rules a group follows. For now only Messages has rules of its own (below); Developer behaves like Writing until its rules arrive in a later version. You can't add, rename or delete groups or change a group's type yet.

On the Style page, each group has a card with its group type, its style, a sample sentence and its apps, each with its icon. Every style can be chosen in every group.

- **Move an app:** click it and choose another group. It leaves the group it was in.
- **Remove an app:** click it and choose **Remove from** the group. It goes back to Other.
- **Add an app:** click **Add app** on a group and pick one of the apps you've dictated into. The menu says which group each one is in now. Adding apps that are open now or by choosing the app file comes in a later version.
- **Restore default groups** puts the built-in groups' styles and apps back. Apps Tiny Wispr doesn't know that you added yourself stay where you put them.

Your changes are kept as changes, so when an update teaches Tiny Wispr a new app, it arrives in its default group unless you placed it yourself.

Icons come from the app itself: on macOS from the app bundle, on Linux from the app's `.desktop` entry. Windows shows a plain tile for now, as does any app whose icon can't be found.

| Style | Result |
| --- | --- |
| **Formal.** | Full capitals and punctuation. The default everywhere. |
| **Casual** | Capitals kept, lighter punctuation. In a Messages group, the final period of a short message is dropped. |
| **very casual** | No capitals at the start of sentences, no final period. |
| **Excited!** | More exclamation marks. |

URLs, email addresses, paths and code keep their capitals and punctuation, and so do the words in your dictionary.

**Try it** at the bottom of the Style page runs the built-in rules on text you type, for the group you pick, and says which group and style it used.

If you used Tiny Wispr before app groups, the style you chose for each category was carried over to the matching group on the first launch after the update. Developer tools took the style you had for Other, which code editors and terminals used before.

## Dictionary

The dictionary has two jobs, on the Dictionary page:

- **Vocabulary.** Add names and jargon ("Kubernetes", "Zoë") so Whisper is nudged to hear them and the language model keeps their spelling.
- **Corrections.** Add a misspelling to replace it with the right word every time ("wispr" → "Wispr").

Matching is whole-word and ignores case. The longest phrase wins, possessives follow ("Bob's"), and your saved capitalisation is used. Words and misspellings can be up to 60 characters. The same word can't be added twice, and a misspelling can't equal its own word.

Each correction counts towards the "fixes made" number on Home.

## Snippets

A snippet is a trigger phrase that expands into longer text, such as "calendar link" → your booking URL. Say the trigger on its own, or inside a sentence. Matching ignores case, and the longest trigger wins.

- A dictation that is only the trigger becomes exactly the expansion, without added punctuation.
- Triggers are up to 60 characters; expansions up to 4,000.
- A trigger can't repeat another one or be the same as a dictionary correction. You get a warning if two triggers are very close, such as one containing the other.

## Try it without dictating

The Style page has a live example: type a sentence and see how your cleanup level, style, dictionary and snippets change it. It only uses the rule-based steps, so it shows what the language model would start from.
