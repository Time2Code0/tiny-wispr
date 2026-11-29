import type { InstructionsScope } from "@/lib/ipc";

import { Section } from "../page";
import { InstructionsEditor, useInstructions } from "./instructions-editor";

const USER: InstructionsScope = { kind: "user" };

/** Your instructions, for every dictation. */
export function YourInstructions({ unused }: { unused: string | null }) {
  const instructions = useInstructions(USER);
  return (
    <Section
      action={
        <span aria-live="polite" className="text-foreground-muted text-xs">
          {instructions.saved ? "Saved" : ""}
        </span>
      }
      description="Tell the language model how you like your text, such as British spelling or no em dashes. Applies to every dictation. A group's or an app's own instructions win where they disagree."
      title="Your instructions"
    >
      <InstructionsEditor
        footnote={unused}
        instructions={instructions}
        label="Your instructions"
        placeholder={"Use British spelling.\nNever use em dashes."}
      />
    </Section>
  );
}
