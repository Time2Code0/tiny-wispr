import { useCallback } from "react";

import { Delete02Icon } from "@hugeicons/core-free-icons";

import { Button } from "@/components/ui/button";
import { pickSkillFolder } from "@/lib/ipc";

import { focusAfterRemoval } from "../focus-after-removal";
import { IconButton } from "../icon-button";
import { Section } from "../page";
import { useSavedSettings } from "../use-saved-settings";

function FolderRow({
  folder,
  onRemove,
}: {
  folder: string;
  onRemove: (folder: string) => void;
}) {
  const remove = useCallback(
    (event: React.MouseEvent<HTMLButtonElement>) => {
      focusAfterRemoval(event.currentTarget.closest("li"), event.currentTarget);
      onRemove(folder);
    },
    [folder, onRemove]
  );
  return (
    <li className="flex items-center justify-between gap-4 py-2 ps-4 pe-2">
      <span className="min-w-0 truncate text-foreground text-sm">{folder}</span>
      <IconButton
        icon={Delete02Icon}
        label={`Remove ${folder}`}
        onClick={remove}
      />
    </li>
  );
}

/** Extra folders whose skill names Developer groups spell exactly. */
export function SkillFolders() {
  const { save, settings } = useSavedSettings();
  const folders = settings?.extraSkillFolders ?? [];

  const add = useCallback(async () => {
    const folder = await pickSkillFolder();
    if (folder && !folders.includes(folder)) {
      save({ extraSkillFolders: [...folders, folder] });
    }
  }, [folders, save]);

  const remove = useCallback(
    (folder: string) =>
      save({ extraSkillFolders: folders.filter((f) => f !== folder) }),
    [folders, save]
  );

  return (
    <Section
      action={
        <Button onClick={add} size="sm" type="button" variant="outline">
          Add folder…
        </Button>
      }
      description="Developer groups spell the skill names from ~/.claude/skills, ~/.agents/skills, installed plugins and the project exactly. Add other skill folders here. Only folder and file names are read."
      title="Skill folders"
    >
      {folders.length > 0 ? (
        <ul
          aria-label="Skill folders"
          className="flex flex-col divide-y rounded-xl border bg-background"
        >
          {folders.map((folder) => (
            <FolderRow folder={folder} key={folder} onRemove={remove} />
          ))}
        </ul>
      ) : null}
    </Section>
  );
}
