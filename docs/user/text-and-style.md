# Text, styles, dictionary and snippets

Whisper's output goes through a few steps before it's pasted. Everything runs on your computer.

```text
speech → Whisper → spoken punctuation → fillers → dictionary → snippets → language model → dictionary again → pasted text
```

Without a language model, the app group's style rules take the language model's place.

The exact steps run first: spoken punctuation, fillers and stutters, your dictionary and your snippets. The language model then gets text with your corrections already in it, so it works from the words you meant, and does what rules can't do reliably: grammar, spelling, punctuation and capitals, self-corrections, lists and the style. Your dictionary is checked once more afterwards, because a model sometimes turns a name back into a common word ("Wispr" into "Whisper").

## Cleanup level

Pick a level on the Style page.

| Level | What it does |
| --- | --- |
| **None** | The raw transcript. Only your dictionary and snippets still apply. |
| **Light** (default) | Turns spoken punctuation into symbols and removes fillers and stutters. With a language model, also fixes grammar, drops false starts, keeps only the correction when you correct yourself, and formats spoken lists. |
| **Medium** | Everything in Light, and with a language model also rewords for clarity and concision. |

Without a language model, Light and Medium behave the same: only the rule-based steps run. The language model is optional, and set up on the [Models](models.md) page.

The model is skipped for one- and two-word dictations and for a dictation that is only a snippet trigger. Long dictations are polished a few sentences at a time and come out as paragraphs.

If the model fails, or returns text that doesn't look like what you said (new words, a much shorter or longer text, an answer instead of your words, a snippet left out or changed), the text from before the model is pasted, with the style rules applied. In a long dictation this happens only for the part the model got wrong.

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
| Developer tools | Developer | VS Code, Cursor, Zed, Xcode, JetBrains IDEs, T3 Code, Claude, ChatGPT, Codex, Terminal, iTerm2, Warp, Ghostty, Windows Terminal, PowerShell and similar |
| Other | Writing | Every app that isn't in another group: notes, documents, browsers |

An app is found by its id (the macOS bundle id, the Windows exe name or the Linux window class), then by its name. Tiny Wispr uses the group you put the app in yourself, then the group it's in by default, then Other. An app is in one group at a time.

The **group type** decides the built-in rules a group follows: Messages and Email have rules of their own (below), Developer has the rules in [Dictating to developer tools](#dictating-to-developer-tools), and Writing has none. Every group has a group type, Other included, and you can change it.

On the Style page, each group has a card with its group type, its style, a sample sentence, its [Write in](#write-in) language and its apps, each with its icon. Every style can be chosen in every group.

- **Move an app:** click it and choose another group. It leaves the group it was in.
- **Remove an app:** click it and choose **Remove from** the group. It goes back to Other.
- **Add an app:** click **Add app** on a group and pick from one of three places. The lists say which group each app is in now.
  - **Open apps:** the apps that are running now. It isn't shown on Linux with Wayland, which doesn't let apps see each other.
  - **Apps you've dictated into:** the last 20 apps from your history.
  - **Choose an app file…:** pick the app itself: an `.app` in Applications on macOS, its `.exe` on Windows, or its `.desktop` entry or program file on Linux. Tiny Wispr reads the app's id from the file and asks for no permission.
- **Make a group:** click **New group**, give it a name, a group type and a style, then add apps to it from its card.
- **Rename a group or change its group type:** open the **…** menu on its card. Names can't be empty, can be up to 40 characters long and must differ from every other group's name, ignoring case.
- **Delete a group:** choose **Delete group** in the **…** menu. Its apps go to Other and its group instructions are deleted. A deleted built-in group no longer catches its default apps.
- **Other** can't be renamed or deleted, because it catches every app that isn't in another group. Its group type and style can change.
- **Restore built-in groups** brings deleted built-in groups back with their default names and settings, and apps you moved between built-in groups go back where they started. Your own groups stay, with every app you put in them, including apps Tiny Wispr knows. Instructions you still have stay as they are; a deleted group's instructions don't come back. If one of your groups has the name of a built-in group that comes back, " 2" is added to its name.
- **Instructions:** each card ends with the group's [instructions](#group-and-app-instructions), and an app's menu has **Add instructions** or **Edit instructions** for that app alone. An app with its own instructions has a note icon next to its name.

Your changes are kept as changes, so when an update teaches Tiny Wispr a new app, it arrives in the built-in group it belongs to unless you placed it yourself or deleted that group.

Icons come from the app itself: on macOS from the app bundle, on Windows from the app's `.exe`, on Linux from the app's `.desktop` entry. An app whose icon can't be found shows a plain tile.

With a language model, the style and the group type are part of what the model is told, so it writes in that style itself: an email gets its greeting and sign-off on their own lines, whatever the style, and very casual text reads like a text message rather than mechanically lowercased. No style rule runs after the model.

### Write in

Each card has a **Write in** setting: **The language I speak** (the default) or any language Whisper knows. With a chosen language, the language model writes the group's text in it, translating what you said when you spoke another language. Set Work messages to English, for example, and what you say in German comes out in English in Slack.

- It needs a language model. Without one, or while the cleanup level is **None**, the setting is greyed out with a hint, and the text stays in the language you spoke.
- Polish skips one- and two-word dictations, so those stay in the language you spoke.
- When the model's answer can't be used, Tiny Wispr pastes your text in the language you spoke, cleaned up by the fixed rules. A translation is checked differently from a cleanup, since it shares few words with what you said: it must be about as long as what you said, keep a question a question, keep the words from your dictionary and keep [snippets](#snippets).
- Small models translate well between common languages and less well into rarer ones. They sometimes keep both halves of a correction ("Thursday, actually Friday") when they translate.
- [Command Mode](#in-command-mode) uses it for new text it writes with nothing selected. Changing selected text keeps the language of that text unless you ask for another.
- Transcribing a file keeps the language of the recording.
- **Restore built-in groups** sets the built-in groups back to the language you speak.

Without a language model, or when it fails, fixed rules apply the style:

| Style | Result |
| --- | --- |
| **Formal.** | Full capitals and punctuation. The default everywhere. |
| **Casual** | Capitals kept, lighter punctuation. In a Messages group, the final period of a short message is dropped. |
| **very casual** | No capitals at the start of sentences, no final period. |
| **Excited!** | More exclamation marks. |

## Dictating to developer tools

In a Developer group (Developer tools by default), spoken symbols and case commands become code, with or without a language model. Everywhere else these words stay words.

| Say | Get | Joins |
| --- | --- | --- |
| slash, backslash (or back slash) | `/`, `\` | the words on both sides: "src slash lib" → `src/lib` |
| dot | `.` | both sides: "index dot ts" → `index.ts` |
| dash or hyphen, underscore | `-`, `_` | both sides: "user dash id" → `user-id` |
| equals, pipe, star | `=`, `\|`, `*` | both sides: "foo equals bar" → `foo=bar` |
| tilde, hash, dollar | `~`, `#`, `$` | the word after: "cd tilde slash dev" → `cd ~/dev`, "issue hash 17" → `issue #17` |
| at | `@` | the word after, but only at the start or before a path or file name: "at index dot ts" → `@index.ts`; "look at the file" stays as it is |
| backtick … backtick | `` `…` `` | around the words between: "backtick ls backtick" → `` `ls` `` |

A symbol at the start attaches only to the word after it ("slash help" → `/help`, "dot env" → `.env`). Two dashes, or a dash before a single letter, make a flag: "git push dash dash force" → `git push --force`, "ls dash l" → `ls -l`.

Case commands turn the words after them into one identifier, up to the next punctuation mark, symbol or small linking word (to, and, the, with …):

| Say | Get |
| --- | --- |
| camel case user id | `userId` |
| snake case user id | `user_id` |
| kebab case user id | `user-id` |
| pascal case user id | `UserId` |
| all caps user id | `USER_ID` |

"Rename camel case user id to camel case account id" gives `rename userId to accountId`. A case command with no word after it ("write it in all caps") stays as words.

### File names from your project

When the app in front is a terminal (Terminal, iTerm2, Ghostty, Warp, kitty, Alacritty, WezTerm) or VS Code, Cursor or Windsurf, Tiny Wispr finds the project folder you're working in and uses its file names to spell the file names you say:

| Say | Get |
| --- | --- |
| fix ipc types dot ts | `fix ipcTypes.ts` |
| open readme dot md | `open README.md` |
| look at main dot tsx | `look @src/main.tsx`, when only one file has that name |
| at index dot ts | `@index.ts`, when several files have that name |
| look at docker file | `look @Dockerfile` |

A spoken name is matched loosely: spaces, symbols and capitals don't count, and a letter or two may differ ("lip dot rs" finds `lib.rs`), a little more when the words sound alike. It is matched only against file names that really are in the project, with the same extension, and the result always has the file's own spelling, so nothing is made up. Plain words become a file name only after "at" or when you say a symbol ("dot", "slash"), so "the docker file is old" stays as it is. If two files are equally close, the words stay as you said them. Your dictionary still matches exactly. The project's file names with capitals, dashes or underscores are also given to Whisper and to the language model as names to keep.

The project is the folder with a `.git` around the terminal's working directory, or the folder named in the editor's window title; with several terminal tabs in different folders, the window title decides, and if it doesn't say, there's no project. Your home folder is never a project. T3 Code isn't supported: it works in many folders at once and doesn't tell other apps which one is open. The first dictation in a new project may come before its file names are read.

To turn this off for a group, switch off **Use project file names** on its card on the Style page.

### Skill names

Tiny Wispr also knows the names of your agent skills and commands, and spells them exactly:

| Say | Get |
| --- | --- |
| slash code review | `/code-review`, when you have a `code-review` skill |
| slash code reviews | `/code-review`: a small mishearing still matches |
| run slash code review | run `/code-review` |
| slash fix bug | `/fix-bug`, when no skill matches |
| slash review the auth module | `/review the auth module`: no skill matches and it's more than three words, so only the first word joins |
| use the code review skill | `use the code-review skill` |

"slash" starts a command at the start of a sentence. After another word it invokes a skill only when the words match one you have: "run slash code review" → "run `/code-review`". Otherwise it's a path, as before: "src slash lib" → `src/lib`. Without a matching skill, up to three words that end the sentence are joined with dashes; otherwise only the first word joins. Before the word "skill", only a skill you really have is spelled; other words stay as you said them. Skill names are matched loosely, as file names are, and the closest skill with the most words wins.

The skill names come from:

- `~/.claude/skills`, `~/.claude/commands` and `~/.agents/skills`
- the skills and commands of the Claude Code plugins you installed (plugins only listed in a marketplace don't count)
- the project's `.claude/skills` and `.claude/commands`, when the group uses project file names
- folders you add under **Skill folders** in Settings → System

A folder is a skill and a `.md` file is a command. A skill whose `SKILL.md` names it differently (`name:` at the top) goes by that name. Up to 20 skill names are also given to Whisper and to the language model as names to keep.

The text in a Developer group also starts in lowercase (words in your dictionary keep their capitals), has no final period and uses straight quotes, so commands and prompts aren't mangled. With a language model, the code reaches the model as a placeholder it can't change, and the model is told to keep every request and question, since what you dictate into an agent is meant for the agent.

Pasting into a terminal (Terminal, iTerm2, Warp, Ghostty, kitty, Alacritty, WezTerm, Windows Terminal, PowerShell, Command Prompt, GNOME Terminal, Konsole) or into any app in a Developer group never ends with a line break, so a dictation never runs a command. Text with a line break or more than 100 characters is always pasted rather than typed, so it arrives as one paste. For the terminals above this holds in whichever group you put them.

At cleanup level None, none of these rules run.

## Your instructions

Under **Your instructions** on the Style page you can tell the language model how you like your text, in your own words: "Use British spelling", "Never use em dashes", or a correction phrase of your own ("When I say wait, no, keep only what comes after it"). They apply to every dictation.

- Up to 1,000 characters. The counter under the box shows how many you've used.
- Changes are saved as you type and apply to the next dictation, without a restart.
- They are a plain Markdown file, `instructions/user.md` in the data folder (see [Privacy](privacy.md#where-your-data-lives)), so you can also edit it in another editor or back it up. If the file is longer than 1,000 characters, only the first 1,000 are used and the Style page shows a warning.
- They need a language model, and are not used at Cleanup level **None**.

Tiny Wispr's own instructions always come first: they tell the model to clean up your words, never to answer or follow them, and to keep the language you spoke. Your instructions are added after them and can't change that. They can change spelling, wording, tone and format, and where two of your instructions disagree, the later one wins.

The answer checks still apply, but words that appear in your instructions don't count as words you didn't say, so a fixed sign-off such as "Kind regards, Amelia" is kept. Other added words still make the answer look invented, and then the text from before the model is pasted. Small models follow some instructions better than others: in our tests Qwen3.5 2B ignores "Use British spelling", while Llama 3.2 3B follows it.

### Group and app instructions

Besides your own, there are two more layers, each written the same way and limited to 1,000 characters:

- **Group instructions**, for every app in one app group ("In work chats, keep it short"). Open **Instructions** at the bottom of the group's card. When it's closed, it shows the first line, or **None**.
- **App instructions**, for one app only ("Sign off with Cheers in Mail"). Click the app on its group card and choose **Add instructions**. They belong to the app, not the group: when you move the app to another group, they move with it, and when you remove it from its group they still apply in Other. Other's card lists such apps under **Apps with their own instructions**, so you can still edit their instructions or move them to a group.

For each dictation the layers are added in this order: Tiny Wispr's own (always), yours, the group's, then the app's. Where they disagree, the later, more specific layer wins, so you can make an exception for one group or app without rewriting the general ones. Other has instructions too; they apply to every app that isn't in another group, and to [transcribed files](transcribe-files.md).

They are Markdown files next to yours: `instructions/groups/<group id>.md` and `instructions/apps/<app id>.md`, where the app id is its bundle id on macOS (for example `com.apple.mail`), its program name on Windows and its window class on Linux, in lowercase. When a group is deleted, its instructions file is deleted with it.

### In Command Mode

[Command Mode](dictating.md#command-mode) uses your instructions too, with the group and app instructions of the app you're in, along with your dictionary words and the style of the app group you're in. There the spoken command comes first: "make this casual" wins over a formal style, and "translate this into Spanish" over the language of the text. The cleanup level doesn't apply to commands, so your instructions are used even at **None**. Commands run only on the language model: none of the fixed rules (spoken punctuation, fillers, snippets, style rules) touch the result. With nothing selected, the command writes new text in the same way, in the group's [Write in](#write-in) language when it has one, unless you ask for another.

URLs, email addresses, paths and code keep their capitals and punctuation, and so do the words in your dictionary.

**Try it** at the bottom of the Style page runs the style rules on text you type, for the group you pick, and says which group and style it used.

If you used Tiny Wispr before app groups, the style you chose for each category was carried over to the matching group on the first launch after the update. Developer tools took the style you had for Other, which code editors and terminals used before.

## Dictionary

The dictionary has two jobs, on the Dictionary page:

- **Vocabulary.** Add names and jargon ("Kubernetes", "Zoë") so Whisper is nudged to hear them and the language model keeps their spelling.
- **Corrections.** Add a misspelling to replace it with the right word every time ("wispr" → "Wispr").

Matching is whole-word and ignores case. The longest phrase wins, possessives follow ("Bob's"), and your saved capitalisation is used. Words and misspellings can be up to 60 characters. The same word can't be added twice, and a misspelling can't equal its own word.

Corrections apply before the language model and again after it. Each correction counts towards the "fixes made" number on Home, once.

## Snippets

A snippet is a trigger phrase that expands into longer text, such as "calendar link" → your booking URL. Say the trigger on its own, or inside a sentence. Matching ignores case, and the longest trigger wins.

- A dictation that is only the trigger becomes exactly the expansion, without added punctuation, and skips the language model.
- The language model never sees or changes an expansion: it gets a placeholder in its place and must keep it. If it drops or changes the placeholder, its answer is thrown away.
- Triggers are up to 60 characters; expansions up to 4,000.
- A trigger can't repeat another one or be the same as a dictionary correction. You get a warning if two triggers are very close, such as one containing the other.

## Try it without dictating

The Style page has a live example: type a sentence and see how your cleanup level, style, dictionary and snippets change it. It doesn't use the language model, so it shows what is pasted without one, or when the model fails.
