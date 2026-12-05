# Tiny Wispr

A local, private dictation app: the user holds a key, speaks, and the cleaned-up text is pasted into the app they are using.

## Dictating

**Dictation**:
One recording, from the moment the user starts speaking to the moment its text is pasted, copied or thrown away.
_Avoid_: Recording, session, transcription

**Pill**:
The small floating capsule at the bottom of the screen that shows a **Dictation**'s state and its **Notices**.
_Avoid_: Flow bar, bubble, overlay, HUD

**Notice**:
A short message the **Pill** shows after something happened, sometimes with one action.
_Avoid_: Toast, notification, alert

**Landing notice**:
The **Notice** after a **Dictation** that shows which app received the text, or that it was copied because no text field had focus.
_Avoid_: Paste confirmation, success toast

## Cleaning up text

**Cleanup level**:
How much the app may change what was said: None, Light or Medium.
_Avoid_: Formatting level, AI level

**Basic cleanup**:
The fixed rules the app always applies (at any **Cleanup level** but None): removing fillers and stutters and turning spoken punctuation into symbols. It is all the cleanup a user gets without a **Language model**.
_Avoid_: Rule-based formatting, smart formatting

**Polish**:
The cleanup the **Language model** does on top of **Basic cleanup**, the **Dictionary** and **Snippets**: spelling, grammar, inferred punctuation and capitals, self-corrections, lists and **Style**. Optional; it only happens when a **Language model** is installed. It never changes a **Snippet**'s expansion.
_Avoid_: AI edit, LLM step, auto-edit

**Instructions**:
Plain-language text that steers **Polish**. Layered, from general to specific: **Default instructions**, Your instructions, Group instructions, App instructions; the more specific layer wins where they disagree.
_Avoid_: Personality, prompt, voice

**Default instructions**:
The app's own **Instructions** that define the job of **Polish**. Always applied first; the user cannot see, change or remove them, only add layers on top.
_Avoid_: System prompt, base personality

**Style**:
A named tone for the text: Formal, Casual, very casual or Excited. Chosen per **App group**. Applied by **Polish** when there is a **Language model**, otherwise by fixed rules.
_Avoid_: Tone, writing mode

**Dictionary**:
The user's words to spell exactly (vocabulary) and misspellings to replace (corrections).
_Avoid_: Vocabulary list, glossary

**Snippet**:
A trigger phrase that the app replaces with a saved expansion.
_Avoid_: Shortcut, text replacement, macro

**Command Mode**:
Speaking an instruction instead of text: the **Language model** changes the selected text, or writes new text at the cursor when nothing is selected.
_Avoid_: Voice command, AI edit, transform

## Apps

**App group**:
A user-managed set of apps that share a **Style**, **Group type** and optional Group instructions. Built-in groups are a starting point; the user can rename, delete or create groups and move any app between them. An app belongs to at most one group.
_Avoid_: Category, app type, app category

**Write in**:
An **App group**'s output language: the language the user speaks (the default) or a chosen one, which **Polish** writes in, translating when needed. Needs a **Language model**.
_Avoid_: Output language, target language, translate to

**Other**:
The fixed **App group** for every app that is in no other group. It cannot be renamed or deleted and has no list of its own.
_Avoid_: Default group, fallback group, uncategorized

**Group type**:
The set of built-in text rules an **App group** follows: Messages (chat, short and light), Email, Writing (no extra rules) or Developer (symbols, paths and exact case for code, terminals and AI tools).
_Avoid_: Kind, category, mode

**App instructions**:
The **Instructions** for one app. They belong to the app and move with it when it changes **App group**.
_Avoid_: Per-app prompt

**Project**:
The folder a Developer **App group**'s app is working in. Its file names and skill names guide how spoken paths and commands are spelled; their contents are never read.
_Avoid_: Workspace, repo, codebase

## Models

**Voice model**:
The model that turns speech into text. Required.
_Avoid_: STT model, Whisper model, transcription model

**Language model**:
The optional model that performs **Polish** and runs on the user's computer.
_Avoid_: LLM, AI model, polish model
