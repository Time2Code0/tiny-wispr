import type { AppGroup } from "@/lib/ipc";

import { useState } from "react";

import { ArrowDown01Icon } from "@hugeicons/core-free-icons";

import { Badge } from "@/components/ui/badge";
import {
  Collapsible,
  CollapsiblePanel,
  CollapsibleTrigger,
} from "@/components/ui/collapsible";
import { Icon } from "@/components/ui/icon";

import { InstructionsEditor, useInstructions } from "./instructions-editor";

/** The first line with text, for the closed editor. */
const summary = (text: string | null) =>
  text
    ?.split("\n")
    .map((line) => line.trim())
    .find(Boolean) ?? null;

/** A group's Instructions, closed to one line until the user opens them. */
export function GroupInstructions({ group }: { group: AppGroup }) {
  const [open, setOpen] = useState(false);
  const instructions = useInstructions({ id: group.id, kind: "group" });
  const first = summary(instructions.text);

  return (
    <Collapsible onOpenChange={setOpen} open={open}>
      <CollapsibleTrigger
        aria-label={`Instructions for ${group.name}`}
        className="-mx-2 flex w-[calc(100%+1rem)] cursor-pointer items-center gap-2 rounded-md px-2 py-1 text-start text-sm outline-none hover:bg-background-muted focus-visible:ring-2 focus-visible:ring-foreground data-panel-open:*:data-[slot=indicator]:rotate-180"
      >
        <span className="shrink-0 font-medium text-foreground">
          Instructions
        </span>
        <span className="min-w-0 flex-1 truncate text-foreground-muted">
          {open ? "" : (first ?? "None")}
        </span>
        {instructions.truncated && !open ? (
          <Badge size="sm" variant="warning">
            Too long
          </Badge>
        ) : null}
        <Icon
          aria-hidden="true"
          className="size-4 shrink-0 text-foreground-muted transition-transform motion-reduce:transition-none"
          data-slot="indicator"
          icon={ArrowDown01Icon}
        />
      </CollapsibleTrigger>
      <CollapsiblePanel className="motion-reduce:transition-none">
        <div className="pt-2">
          <InstructionsEditor
            autoFocus
            footnote={`For every app in ${group.name}. They win over yours where they disagree.`}
            instructions={instructions}
            label={`Instructions for ${group.name}`}
            placeholder="Keep it short."
            rows={3}
            savedInline
          />
        </div>
      </CollapsiblePanel>
    </Collapsible>
  );
}
