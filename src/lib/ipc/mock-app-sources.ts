// The browser mock's stand-ins for the two OS app sources: the apps that
// are open now and an app file the person chose.
import type { AppRef } from "./types";

import { IpcError } from "./errors";

const OPEN_APPS: readonly AppRef[] = [
  { id: "com.figma.Desktop", name: "Figma" },
  { id: "com.apple.mail", name: "Mail" },
  { id: "notion.id", name: "Notion" },
  { id: "com.tinyspeck.slackmacgap", name: "Slack" },
  { id: "com.apple.Terminal", name: "Terminal" },
  { id: "com.microsoft.VSCode", name: "Visual Studio Code" },
];

/** Bundle ids of the `.app` files the mock knows; any other bundle gets a
 * made-up id from its name. */
const BUNDLE_IDS: Readonly<Record<string, string>> = {
  Figma: "com.figma.Desktop",
  Linear: "com.linear",
  Notion: "notion.id",
  Obsidian: "md.obsidian",
};

/** Mirrors `tw_os::apps::running`, which sorts by name. */
export function openApps(): AppRef[] {
  return [...OPEN_APPS];
}

/** The file the mock's picker "chooses". */
export const MOCK_APP_FILE = "/Applications/Figma.app";

const BASE_NAME = /[^/\\]+$/;
const EXTENSION = /\.([^.]+)$/;

/** Mirrors `tw_os::apps::from_file` without reading the file: a `.app`
 * goes by its bundle id, an `.exe` by its file name, a `.desktop` entry by
 * its file name. Anything else isn't an app. */
export function appFromFile(path: string): AppRef {
  const file = BASE_NAME.exec(path)?.[0] ?? path;
  const extension = EXTENSION.exec(file)?.[1]?.toLowerCase();
  const stem = file.replace(EXTENSION, "");
  switch (extension) {
    case "app":
      return {
        id: BUNDLE_IDS[stem] ?? `com.example.${stem.toLowerCase()}`,
        name: stem,
      };
    case "exe":
      return { id: file, name: stem };
    case "desktop":
      return { id: stem, name: stem };
    default:
      throw new IpcError("invalidInput", `${file} isn't an app`);
  }
}
