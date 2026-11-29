import type { InstructionsScope } from "@/lib/ipc";

import { useCallback, useEffect, useId, useRef, useState } from "react";

import { Alert02Icon } from "@hugeicons/core-free-icons";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Icon } from "@/components/ui/icon";
import { Textarea } from "@/components/ui/textarea";
import { getInstructions, setInstructions } from "@/lib/ipc";
import { MAX_INSTRUCTIONS_CHARS } from "@/lib/ipc/types";

const SAVE_DELAY_MS = 600;
const SAVED_MS = 2000;
const LIMIT = MAX_INSTRUCTIONS_CHARS.toLocaleString("en");

/** Characters as the app counts them: an emoji is one. */
const charCount = (text: string) => Array.from(text).length;

const clamp = (text: string) =>
  charCount(text) > MAX_INSTRUCTIONS_CHARS
    ? Array.from(text).slice(0, MAX_INSTRUCTIONS_CHARS).join("")
    : text;

export interface Instructions {
  change: (event: React.ChangeEvent<HTMLTextAreaElement>) => void;
  error: string | null;
  flush: () => Promise<void>;
  saved: boolean;
  /** `null` until the file is read. */
  text: string | null;
  truncated: boolean;
}

/**
 * One Instructions layer, saved shortly after typing stops and on blur. The
 * file is read again when the window regains focus, so edits made in another
 * editor show up here. `onSaved` runs after each save.
 */
export function useInstructions(
  scope: InstructionsScope,
  onSaved?: (text: string) => void
): Instructions {
  const [text, setText] = useState<string | null>(null);
  const [truncated, setTruncated] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const savedCallback = useRef(onSaved);
  savedCallback.current = onSaved;
  const { kind } = scope;
  const id = scope.kind === "user" ? "" : scope.id;

  const load = useCallback(async () => {
    if (pending.current !== null) {
      return;
    }
    const target: InstructionsScope = kind === "user" ? { kind } : { id, kind };
    try {
      const file = await getInstructions(target);
      setText(file.text);
      setTruncated(file.truncated);
    } catch (caught) {
      setText((current) => current ?? "");
      setError(
        caught instanceof Error ? caught.message : "Couldn't read that."
      );
    }
  }, [id, kind]);

  const flush = useCallback(async () => {
    clearTimeout(timer.current);
    const next = pending.current;
    if (next === null) {
      return;
    }
    pending.current = null;
    const target: InstructionsScope = kind === "user" ? { kind } : { id, kind };
    try {
      await setInstructions(target, next);
      setTruncated(false);
      setError(null);
      setSaved(true);
      savedCallback.current?.(next);
    } catch (caught) {
      setError(
        caught instanceof Error ? caught.message : "Couldn't save that."
      );
    }
  }, [id, kind]);

  useEffect(() => {
    load();
    window.addEventListener("focus", load);
    return () => {
      window.removeEventListener("focus", load);
      flush();
    };
  }, [flush, load]);

  useEffect(() => {
    if (!saved) {
      return;
    }
    const done = setTimeout(() => setSaved(false), SAVED_MS);
    return () => clearTimeout(done);
  }, [saved]);

  const change = useCallback(
    (event: React.ChangeEvent<HTMLTextAreaElement>) => {
      const next = clamp(event.target.value);
      setText(next);
      setSaved(false);
      pending.current = next;
      clearTimeout(timer.current);
      timer.current = setTimeout(flush, SAVE_DELAY_MS);
    },
    [flush]
  );

  return { change, error, flush, saved, text, truncated };
}

/** The textarea for one layer, with its counter and the warning for a file
 * that is over the limit. */
export function InstructionsEditor({
  autoFocus,
  footnote,
  instructions,
  label,
  placeholder,
  rows = 4,
  savedInline = false,
}: {
  autoFocus?: boolean;
  footnote?: string | null;
  instructions: Instructions;
  label: string;
  placeholder: string;
  rows?: number;
  /** Shows "Saved" next to the counter, for editors without their own spot
   * for it. */
  savedInline?: boolean;
}) {
  const inputId = useId();
  const counterId = useId();
  const { change, error, flush, saved, text, truncated } = instructions;
  const count = charCount(text ?? "");
  const input = useRef<HTMLTextAreaElement>(null);
  const loaded = text !== null;
  // The textarea is disabled until the file is read, so `autoFocus` would
  // find nothing to focus.
  useEffect(() => {
    if (autoFocus && loaded) {
      input.current?.focus();
    }
  }, [autoFocus, loaded]);

  return (
    <div className="flex flex-col gap-3">
      {truncated ? (
        <Alert variant="warning">
          <Icon aria-hidden="true" icon={Alert02Icon} />
          <AlertTitle>These instructions are too long</AlertTitle>
          <AlertDescription>
            The file has more than {LIMIT} characters, so only the first {LIMIT}{" "}
            are used. Shorten it here to keep the part you need.
          </AlertDescription>
        </Alert>
      ) : null}
      <div className="flex flex-col gap-1.5">
        <label className="sr-only" htmlFor={inputId}>
          {label}
        </label>
        <Textarea
          aria-describedby={counterId}
          disabled={!loaded}
          id={inputId}
          onBlur={flush}
          onChange={change}
          placeholder={placeholder}
          ref={input}
          rows={rows}
          value={text ?? ""}
        />
        <div className="flex items-start justify-between gap-3">
          <p className="text-pretty text-foreground-muted text-xs">
            {footnote ?? ""}
          </p>
          <p className="flex shrink-0 gap-2 text-foreground-muted text-xs tabular-nums">
            {savedInline ? (
              <span aria-live="polite">{saved ? "Saved" : ""}</span>
            ) : null}
            <span id={counterId}>
              {count.toLocaleString("en")} / {LIMIT}
            </span>
          </p>
        </div>
        {error ? (
          <p className="text-destructive-foreground text-sm">{error}</p>
        ) : null}
      </div>
    </div>
  );
}
