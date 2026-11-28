import { describe, expect, it, vi } from "vitest";

import { createIconCache } from "./icon-cache";

describe("createIconCache", () => {
  it("asks the backend once per app id and keeps a missing icon", async () => {
    const load = vi.fn((id: string) =>
      Promise.resolve(
        id === "com.example.icon" ? "data:image/png;base64,AQID" : null
      )
    );
    const iconFor = createIconCache(load);
    expect(await iconFor("com.example.icon")).toBe(
      "data:image/png;base64,AQID"
    );
    expect(await iconFor("COM.EXAMPLE.ICON")).toBe(
      "data:image/png;base64,AQID"
    );
    expect(await iconFor("com.example.none")).toBeNull();
    expect(await iconFor("com.example.none")).toBeNull();
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("treats a failed lookup as no icon", async () => {
    const load = vi.fn(() => Promise.reject(new Error("gone")));
    expect(await createIconCache(load)("com.example.fails")).toBeNull();
  });
});
