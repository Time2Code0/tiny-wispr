import { describe, expect, it } from "vitest";

import { IpcError } from "./errors";
import { appFromFile, openApps } from "./mock-app-sources";

describe("mock app sources", () => {
  it("lists open apps once each, sorted by name", () => {
    const names = openApps().map((app) => app.name);
    expect(names.length).toBeGreaterThan(3);
    expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, "en")));
    expect(new Set(openApps().map((app) => app.id)).size).toBe(names.length);
  });

  it("reads an app's id from its app file like the OS crate", () => {
    expect(appFromFile("/Applications/Figma.app")).toEqual({
      id: "com.figma.Desktop",
      name: "Figma",
    });
    expect(appFromFile("C:\\Program Files\\Notion\\Notion.exe")).toEqual({
      id: "Notion.exe",
      name: "Notion",
    });
    expect(appFromFile("/usr/share/applications/code.desktop")).toEqual({
      id: "code",
      name: "code",
    });
  });

  it("refuses a file that isn't an app", () => {
    expect(() => appFromFile("/Users/amelia/notes.txt")).toThrow(
      new IpcError("invalidInput", "notes.txt isn't an app")
    );
  });
});
