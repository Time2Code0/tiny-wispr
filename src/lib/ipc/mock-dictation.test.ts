import type { DictationState, HistoryEntry } from "./types";

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createMockBackend, type MockControls } from "./mock";

interface Inspectable {
  dictation: DictationState;
  history: HistoryEntry[];
}

async function polishing() {
  vi.stubGlobal("window", { location: { pathname: "/pill.html" } });
  const backend = createMockBackend();
  const mock = window.__tinyWisprMock as MockControls;
  const state = mock.state as Inspectable;
  mock.settings({ llmModel: "qwen", sttModel: "base" });
  mock.slowPolish(true);
  const before = state.history.length;
  const started = backend.invoke("start_dictation", { mode: "handsFree" });
  await vi.advanceTimersByTimeAsync(2000);
  await started;
  const stopped = backend.invoke("stop_dictation", undefined);
  await vi.advanceTimersByTimeAsync(1000);
  await stopped;
  expect(state.dictation.stage).toBe("polishing");
  return { backend, before, state };
}

describe("mock slow Polish", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("runs out of time and pastes without it, with a notice", async () => {
    const { before, state } = await polishing();
    await vi.advanceTimersByTimeAsync(19_000);
    expect(state.dictation.stage).toBe("polishing");
    await vi.advanceTimersByTimeAsync(1000);
    expect(state.dictation.notice?.kind).toBe("polishTimedOut");
    expect(state.history).toHaveLength(before + 1);
    const [entry] = state.history;
    expect(entry?.finalText).toBe(entry?.rawText);
  });

  it("is skipped by cancel, pasting the text from before Polish", async () => {
    const { backend, before, state } = await polishing();
    const cancelled = backend.invoke("cancel_dictation", undefined);
    await vi.advanceTimersByTimeAsync(100);
    await cancelled;
    expect(state.dictation.notice?.kind).toBe("landed");
    expect(state.history).toHaveLength(before + 1);
    const [entry] = state.history;
    expect(entry?.finalText).toBe(entry?.rawText);
  });
});

describe("mock Command Mode", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("cancels an edit without pasting or undo", async () => {
    vi.stubGlobal("window", { location: { pathname: "/pill.html" } });
    const backend = createMockBackend();
    const mock = window.__tinyWisprMock as MockControls;
    const state = mock.state as Inspectable;
    const before = state.history.length;
    mock.setPhase("processing", { mode: "command", stage: "editing" });
    await backend.invoke("cancel_dictation", undefined);
    expect(state.dictation.notice).toEqual({
      action: null,
      app: null,
      kind: "cancelled",
      text: "Command cancelled",
    });
    expect(state.history).toHaveLength(before);
  });
});

describe("mock instructions", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("gives a dictation the layers of its app and group", async () => {
    vi.stubGlobal("window", { location: { pathname: "/pill.html" } });
    const backend = createMockBackend();
    const mock = window.__tinyWisprMock as MockControls;
    const state = mock.state as Inspectable & {
      lastInstructions: { app: string; group: string; user: string } | null;
    };
    mock.settings({ llmModel: null, sttModel: "base" });
    const settle = async <T>(call: Promise<T>) => {
      await vi.advanceTimersByTimeAsync(500);
      return call;
    };
    await settle(
      backend.invoke("set_instructions", {
        scope: { id: "com.tinyspeck.slackmacgap", kind: "app" },
        text: "No emoji.",
      })
    );
    await settle(
      backend.invoke("set_instructions", {
        scope: { id: "work-messages", kind: "group" },
        text: "Keep it short.",
      })
    );
    // The app's other id finds the same file.
    expect(
      await settle(
        backend.invoke("get_instructions", {
          scope: { id: "Slack", kind: "app" },
        })
      )
    ).toEqual({ text: "No emoji.", truncated: false });
    // The sample apps take turns; make the next dictation's Slack.
    state.history.length = 0;
    const started = backend.invoke("start_dictation", { mode: "handsFree" });
    await vi.advanceTimersByTimeAsync(2000);
    await started;
    const stopped = backend.invoke("stop_dictation", undefined);
    await vi.advanceTimersByTimeAsync(3000);
    await stopped;
    const [entry] = state.history;
    expect(entry?.app?.name).toBe("Slack");
    expect(state.lastInstructions).toEqual({
      app: "No emoji.",
      group: "Keep it short.",
      user: "",
    });
  });
});

describe("mock Landing notice", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  async function dictate(landingNotice: boolean) {
    vi.stubGlobal("window", { location: { pathname: "/pill.html" } });
    const backend = createMockBackend();
    const mock = window.__tinyWisprMock as MockControls;
    const state = mock.state as Inspectable;
    mock.settings({ landingNotice, llmModel: null, sttModel: "base" });
    const started = backend.invoke("start_dictation", { mode: "handsFree" });
    await vi.advanceTimersByTimeAsync(1000);
    await started;
    const stopped = backend.invoke("stop_dictation", undefined);
    await vi.advanceTimersByTimeAsync(1000);
    await stopped;
    return { mock, state };
  }

  it("shows the app the text was pasted into, for 1.5 seconds", async () => {
    const { state } = await dictate(true);
    const app = state.history[0]?.app;
    expect(state.dictation.notice).toEqual({
      action: null,
      app,
      kind: "landed",
      text: `Pasted into ${app?.name}`,
    });
    await vi.advanceTimersByTimeAsync(1500);
    expect(state.dictation.phase).toBe("idle");
  });

  it("shows nothing when turned off, but Copied to clipboard still shows", async () => {
    const { mock, state } = await dictate(false);
    expect(state.dictation.phase).toBe("idle");
    mock.notice("copied");
    expect(state.dictation.notice?.text).toBe("Copied to clipboard");
    expect(state.dictation.notice?.app).toEqual(state.history[0]?.app);
  });
});
