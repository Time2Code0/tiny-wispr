import type { AppGroup } from "@/lib/ipc";

import { useCallback, useId, useState } from "react";

import {
  Select,
  SelectItem,
  SelectPopup,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useIpcQuery } from "@/hooks/use-ipc-query";
import { useSettings } from "@/hooks/use-settings";
import { listModels, updateAppGroup } from "@/lib/ipc";
import { isLanguage, WHISPER_LANGUAGES } from "@/lib/languages";

import { hashFor } from "../route";

const MODELS_EVENTS = ["models:changed"] as const;

/** Not a language code, so it can't clash with one. */
const SPOKEN = "spoken";

export const WRITE_IN_ITEMS = [
  { label: "The language I speak", value: SPOKEN },
  ...WHISPER_LANGUAGES.map((l) => ({ label: l.name, value: l.code })),
];

/** Why "Write in" can't be used now, or `null` when it can. */
export function writeInUnavailable(
  cleanupLevel: string,
  hasLanguageModel: boolean
): string | null {
  if (cleanupLevel === "none") {
    return "Not used while Auto cleanup is None.";
  }
  return hasLanguageModel ? null : "Needs a language model.";
}

/** A group's "Write in" language: the one the user speaks, or a chosen one
 * the language model writes in. */
export function WriteIn({ group }: { group: AppGroup }) {
  const id = useId();
  const [error, setError] = useState<string | null>(null);
  const { settings } = useSettings();
  const models = useIpcQuery(listModels, MODELS_EVENTS);
  const downloaded = models.data?.some(
    (m) => m.kind === "language" && m.status.state === "downloaded"
  );
  const languageModel = models.data?.some(
    (m) =>
      m.kind === "language" &&
      m.id === settings?.llmModel &&
      m.status.state === "downloaded"
  );
  const unavailable =
    settings && models.data
      ? writeInUnavailable(settings.cleanupLevel, languageModel ?? false)
      : null;
  const change = useCallback(
    async (next: unknown) => {
      if (next !== SPOKEN && !(typeof next === "string" && isLanguage(next))) {
        return;
      }
      try {
        await updateAppGroup(group.id, {
          writeIn: next === SPOKEN ? null : next,
        });
        setError(null);
      } catch (caught) {
        setError(
          caught instanceof Error ? caught.message : "Couldn't save that."
        );
      }
    },
    [group.id]
  );

  return (
    <div className="flex items-start justify-between gap-3">
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="font-medium text-foreground text-sm" id={id}>
          Write in
        </span>
        <p
          className="text-pretty text-foreground-muted text-xs"
          id={`${id}-description`}
        >
          {error ??
            unavailable ??
            "The language model writes in this language."}
          {unavailable === "Needs a language model." ? (
            <>
              {" "}
              <a
                className="text-foreground underline underline-offset-2"
                href={hashFor("models")}
              >
                {downloaded ? "Choose one in Models" : "Get one in Models"}
              </a>
            </>
          ) : null}
        </p>
      </div>
      <Select
        disabled={unavailable !== null}
        items={WRITE_IN_ITEMS}
        onValueChange={change}
        value={group.writeIn ?? SPOKEN}
      >
        <SelectTrigger
          aria-describedby={`${id}-description`}
          aria-label={`Write in for ${group.name}`}
          className="w-48 shrink-0"
          size="sm"
        >
          <SelectValue />
        </SelectTrigger>
        <SelectPopup>
          {WRITE_IN_ITEMS.map((item) => (
            <SelectItem key={item.value} value={item.value}>
              {item.label}
            </SelectItem>
          ))}
        </SelectPopup>
      </Select>
    </div>
  );
}
