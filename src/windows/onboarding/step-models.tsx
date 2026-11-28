import type { HardwareInfo, Settings } from "@/lib/ipc";

import { useCallback } from "react";

import { ModelList } from "@/components/model-list";
import { useIpcQuery } from "@/hooks/use-ipc-query";
import { getHardwareInfo, getRecommendation } from "@/lib/ipc";

const GIB = 1024 ** 3;

/** "Apple M3 Max · 36 GB of memory", or cores and architecture without a name. */
export function machineSummary(hardware: HardwareInfo): string {
  const processor = hardware.cpuName ?? [
    hardware.appleSilicon ? "Apple silicon" : hardware.arch,
    `${hardware.cpuCores} cores`,
  ];
  return [
    processor,
    `${Math.round(hardware.totalMemoryBytes / GIB)} GB of memory`,
  ]
    .flat()
    .join(" · ");
}

type Update = (patch: Partial<Settings>) => Promise<unknown>;

const logError = (error: unknown) => {
  console.error("Could not save the model choice", error);
};

/** The computer, and why the recommended model of `kind` suits it. */
function MachineLine({ kind }: { kind: "language" | "voice" }) {
  const hardware = useIpcQuery(getHardwareInfo);
  const recommendation = useIpcQuery(getRecommendation);
  const reason = recommendation.data?.[kind]?.reason;
  if (!hardware.data) {
    return null;
  }
  return (
    <p className="text-foreground-muted text-xs">
      <span className="font-medium text-foreground">
        {machineSummary(hardware.data)}
      </span>
      {reason ? ` · ${reason}` : null}
    </p>
  );
}

export function VoiceModelStep({
  settings,
  update,
}: {
  settings: Settings;
  update: Update;
}) {
  const select = useCallback(
    (id: string) => {
      update({ sttModel: id }).catch(logError);
    },
    [update]
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <MachineLine kind="voice" />
      <ModelList
        className="min-h-0 flex-1"
        kind="voice"
        languages={settings.languages}
        onSelect={select}
        selectedId={settings.sttModel}
      />
    </div>
  );
}

/**
 * The language models with the one that suits this computer on top. The
 * cleanup level is left to the Style page, so the list has the room.
 */
export function PolishStep({
  settings,
  update,
}: {
  settings: Settings;
  update: Update;
}) {
  const select = useCallback(
    (id: string) => {
      update({ llmModel: id }).catch(logError);
    },
    [update]
  );
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <MachineLine kind="language" />
      <ModelList
        className="min-h-0 flex-1"
        kind="language"
        liftRecommended
        onSelect={select}
        selectedId={settings.llmModel}
      />
    </div>
  );
}
