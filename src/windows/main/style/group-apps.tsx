import type { AppGroup, AppRef, RecentApp } from "@/lib/ipc";

import { useCallback, useRef, useState } from "react";

import { NoteIcon, PlusSignIcon } from "@hugeicons/core-free-icons";
import { cn } from "cn";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogPanel,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import { Icon } from "@/components/ui/icon";
import {
  Menu,
  MenuGroup,
  MenuGroupLabel,
  MenuItem,
  MenuPopup,
  MenuSeparator,
  MenuTrigger,
} from "@/components/ui/menu";
import { useAppIcon } from "@/hooks/use-app-icon";
import { listRecentApps } from "@/lib/ipc";

import { InstructionsEditor, useInstructions } from "./instructions-editor";
import { OTHER_GROUP_ID } from "./styles";

export type PlaceApp = (app: AppRef, groupId: string) => void;

/** An app's icon, or a neutral tile while it loads and when it has none. */
export function AppIcon({ id, className }: { className?: string; id: string }) {
  const icon = useAppIcon(id);
  return icon ? (
    <img
      alt=""
      className={cn("size-4 shrink-0 rounded-sm", className)}
      draggable={false}
      height={16}
      src={icon}
      width={16}
    />
  ) : (
    <span
      aria-hidden="true"
      className={cn(
        "size-4 shrink-0 rounded-sm border bg-background-muted",
        className
      )}
    />
  );
}

/** A menu item that puts `app` in group `groupId`. */
function PlaceItem({
  app,
  children,
  groupId,
  onPlace,
}: {
  app: AppRef;
  children: React.ReactNode;
  groupId: string;
  onPlace: PlaceApp;
}) {
  const place = useCallback(
    () => onPlace(app, groupId),
    [app, groupId, onPlace]
  );
  return <MenuItem onClick={place}>{children}</MenuItem>;
}

/** The editor for one app's App instructions, mounted while its dialog is
 * open. */
function AppInstructionsEditor({
  app,
  onSaved,
}: {
  app: AppRef;
  onSaved: () => void;
}) {
  const instructions = useInstructions({ id: app.id, kind: "app" }, onSaved);
  return (
    <InstructionsEditor
      autoFocus
      instructions={instructions}
      label={`Instructions for ${app.name}`}
      placeholder="Sign off with Cheers."
      savedInline
    />
  );
}

function AppChip({
  app,
  group,
  groups,
  hasInstructions,
  onInstructionsSaved,
  onPlace,
}: {
  app: AppRef;
  group: AppGroup;
  groups: AppGroup[];
  hasInstructions: boolean;
  onInstructionsSaved: () => void;
  onPlace: PlaceApp;
}) {
  const [editing, setEditing] = useState(false);
  const edit = useCallback(() => setEditing(true), []);
  const chip = useRef<HTMLButtonElement>(null);
  const targets = groups.filter(
    (g) => g.id !== group.id && g.id !== OTHER_GROUP_ID
  );
  return (
    <li className="flex">
      <Menu>
        <MenuTrigger
          ref={chip}
          render={<Button size="xs" type="button" variant="outline" />}
        >
          <AppIcon id={app.id} />
          {app.name}
          {hasInstructions ? (
            <>
              <Icon
                aria-hidden="true"
                className="text-foreground-muted"
                icon={NoteIcon}
              />
              <span className="sr-only">, has its own instructions</span>
            </>
          ) : null}
        </MenuTrigger>
        <MenuPopup align="start">
          <MenuItem onClick={edit}>
            {hasInstructions ? "Edit instructions" : "Add instructions"}
          </MenuItem>
          <MenuSeparator />
          <MenuGroup>
            <MenuGroupLabel>Move to</MenuGroupLabel>
            {targets.map((target) => (
              <PlaceItem
                app={app}
                groupId={target.id}
                key={target.id}
                onPlace={onPlace}
              >
                {target.name}
              </PlaceItem>
            ))}
          </MenuGroup>
          <MenuSeparator />
          <PlaceItem app={app} groupId={OTHER_GROUP_ID} onPlace={onPlace}>
            Remove from {group.name}
          </PlaceItem>
        </MenuPopup>
      </Menu>
      <Dialog onOpenChange={setEditing} open={editing}>
        <DialogPopup finalFocus={chip}>
          <DialogHeader>
            <DialogTitle>Instructions for {app.name}</DialogTitle>
            <DialogDescription>
              Only for {app.name}, in whichever group it's in. They win over the
              group's and yours where they disagree.
            </DialogDescription>
          </DialogHeader>
          <DialogPanel>
            <AppInstructionsEditor app={app} onSaved={onInstructionsSaved} />
          </DialogPanel>
          <DialogFooter>
            <DialogClose render={<Button type="button" />}>Done</DialogClose>
          </DialogFooter>
        </DialogPopup>
      </Dialog>
    </li>
  );
}

function AddApp({
  group,
  groups,
  onPlace,
}: {
  group: AppGroup;
  groups: AppGroup[];
  onPlace: PlaceApp;
}) {
  const [recent, setRecent] = useState<RecentApp[] | null>(null);
  const load = useCallback((open: boolean) => {
    if (open) {
      listRecentApps()
        .then(setRecent)
        .catch(() => setRecent([]));
    }
  }, []);
  const candidates = recent?.filter((app) => app.groupId !== group.id) ?? [];
  const groupName = (id: string) => groups.find((g) => g.id === id)?.name;

  return (
    <li className="flex">
      <Menu onOpenChange={load}>
        <MenuTrigger
          render={
            <Button
              aria-label={`Add an app to ${group.name}`}
              size="xs"
              type="button"
              variant="ghost"
            />
          }
        >
          <Icon aria-hidden="true" icon={PlusSignIcon} />
          Add app
        </MenuTrigger>
        <MenuPopup align="start" className="max-h-80">
          <MenuGroup>
            <MenuGroupLabel>Apps you've dictated into</MenuGroupLabel>
            {recent !== null && candidates.length === 0 ? (
              <MenuItem disabled>
                {recent.length === 0
                  ? "Dictate into an app to add it here"
                  : "They're all in this group"}
              </MenuItem>
            ) : null}
            {candidates.map((app) => (
              <PlaceItem
                app={app}
                groupId={group.id}
                key={app.id}
                onPlace={onPlace}
              >
                <AppIcon id={app.id} />
                <span className="truncate">{app.name}</span>
                {app.groupId === OTHER_GROUP_ID ? null : (
                  <span className="ms-auto ps-4 text-foreground-muted text-xs">
                    {groupName(app.groupId)}
                  </span>
                )}
              </PlaceItem>
            ))}
          </MenuGroup>
        </MenuPopup>
      </Menu>
    </li>
  );
}

/** The apps of one group, each with a menu to edit its instructions, move
 * or remove it, and a menu to add an app from history. */
export function GroupApps({
  appsWithInstructions,
  group,
  groups,
  onInstructionsSaved,
  onPlace,
}: {
  /** Ids of the apps that have App instructions. */
  appsWithInstructions: readonly string[];
  group: AppGroup;
  groups: AppGroup[];
  onInstructionsSaved: () => void;
  onPlace: PlaceApp;
}) {
  return (
    <ul aria-label={`Apps in ${group.name}`} className="flex flex-wrap gap-1.5">
      {group.apps.map((app) => (
        <AppChip
          app={app}
          group={group}
          groups={groups}
          hasInstructions={appsWithInstructions.includes(app.id)}
          key={app.id}
          onInstructionsSaved={onInstructionsSaved}
          onPlace={onPlace}
        />
      ))}
      <AddApp group={group} groups={groups} onPlace={onPlace} />
    </ul>
  );
}
