# Polish runs on prepared text, between two dictionary passes

The language model now does the cleanup that rules can't do reliably (spelling, inferred punctuation and capitals, self-corrections, lists, style), and the rules keep only what is exact: fillers and stutters, spoken punctuation, the dictionary and snippets. The order is basic cleanup → dictionary → snippets → Polish → dictionary again. The model sees the user's corrections already applied, so it works from the right words, and snippet expansions are swapped for placeholders it must leave alone, so it can't rewrite a URL or an address. The second dictionary pass is a cheap check, because models sometimes turn a corrected name back into a common word ("Wispr" → "Whisper"). Style is part of what the model is told; the style rules only run when there is no model, because rules applied before the model would be undone by it and rules applied after it fight its output. Any failure (no model, a rejected answer, a lost placeholder, the time limit, `Esc` while polishing) pastes the text as it was before Polish.

## Considered options

- **Dictionary and snippets after the model (the previous order).** Keeps expansions out of the model's reach without placeholders, but the model then edits the misheard word instead of the corrected one, and spells names from its own guess.
- **Style rules after the model.** Reliable lowercase and final periods, but it overrides what the user's instructions and the model decided, and makes very casual text from a capitalised answer by brute force.
