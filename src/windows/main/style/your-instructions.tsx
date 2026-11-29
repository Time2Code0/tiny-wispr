import type { InstructionsScope } from "@/lib/ipc";

import { useCallback, useEffect, useId, useRef, useState } from "react";

import { Alert02Icon } from "@hugeicons/core-free-icons";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Icon } from "@/components/ui/icon";
import { Textarea } from "@/components/ui/textarea";
import { getInstructions, setInstructions } from "@/lib/ipc";
import { MAX_INSTRUCTIONS_CHARS } from "@/lib/ipc/types";

import { Section } from "../page";

const USER: InstructionsScope = { kind: "user" };
const SAVE_DELAY_MS = 600;
const SAVED_MS = 2000;
const LIMIT = MAX_INSTRUCTIONS_CHARS.toLocaleString("en");

/** Characters as the app counts them: an emoji is one. */
const charCount = (text: string) => Array.from(text).length;

const clamp = (text: string) =>
  charCount(text) > MAX_INSTRUCTIONS_CHARS
    ? Array.from(text).slice(0, MAX_INSTRUCTIONS_CHARS).join("")
    : text;

/**
 * Your instructions, saved shortly after typing stops and on blur. The file
 * is read again when the window regains focus, so edits made in another
 * editor show up here.
 */
export function YourInstructions({ unused }: { unused: string | null }) {
  const inputId = useId();
  const counterId = useId();
  const [text, setText] = useState<string | null>(null);
  const [truncated, setTruncated] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const load = useCallback(async () => {
    if (pending.current !== null) {
      return;
    }
    try {
      const file = await getInstructions(USER);
      setText(file.text);
      setTruncated(file.truncated);
    } catch (caught) {
      setText((current) => current ?? "");
      setError(
        caught instanceof Error ? caught.message : "Couldn't read that."
      );
    }
  }, []);

  const flush = useCallback(async () => {
    clearTimeout(timer.current);
    const next = pending.current;
    if (next === null) {
      return;
    }
    pending.current = null;
    try {
      await setInstructions(USER, next);
      setTruncated(false);
      setError(null);
      setSaved(true);
    } catch (caught) {
      setError(
        caught instanceof Error ? caught.message : "Couldn't save that."
      );
    }
  }, []);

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

  const count = charCount(text ?? "");

  return (
    <Section
      action={
        <span aria-live="polite" className="text-foreground-muted text-xs">
          {saved ? "Saved" : ""}
        </span>
      }
      description="Tell the language model how you like your text, such as British spelling or no em dashes. Applies to every dictation."
      title="Your instructions"
    >
      {truncated ? (
        <Alert variant="warning">
          <Icon aria-hidden="true" icon={Alert02Icon} />
          <AlertTitle>Your instructions are too long</AlertTitle>
          <AlertDescription>
            The file has more than {LIMIT} characters, so only the first {LIMIT}{" "}
            are used. Shorten it here to keep the part you need.
          </AlertDescription>
        </Alert>
      ) : null}
      <div className="flex flex-col gap-1.5">
        <label className="sr-only" htmlFor={inputId}>
          Your instructions
        </label>
        <Textarea
          aria-describedby={counterId}
          disabled={text === null}
          id={inputId}
          onBlur={flush}
          onChange={change}
          placeholder={"Use British spelling.\nNever use em dashes."}
          rows={4}
          value={text ?? ""}
        />
        <div className="flex items-start justify-between gap-3">
          <p className="text-pretty text-foreground-muted text-xs">
            {unused ?? ""}
          </p>
          <p
            className="shrink-0 text-foreground-muted text-xs tabular-nums"
            id={counterId}
          >
            {count.toLocaleString("en")} / {LIMIT}
          </p>
        </div>
        {error ? (
          <p className="text-destructive-foreground text-sm">{error}</p>
        ) : null}
      </div>
    </Section>
  );
}
