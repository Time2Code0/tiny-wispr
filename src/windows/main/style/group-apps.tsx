import type { ReactNode } from "react";
import type { AppGroup, AppRef, RecentApp } from "@/lib/ipc";

import { useCallback, useId, useRef, useState } from "react";

import { NoteIcon, PlusSignIcon } from "@hugeicons/core-free-icons";

import { AppIcon } from "@/components/app-icon";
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
  MenuSub,
  MenuSubPopup,
  MenuSubTrigger,
  MenuTrigger,
} from "@/components/ui/menu";
import { toastManager } from "@/components/ui/toast";
import {
  listOpenApps,
  listRecentApps,
  pickAppFile,
  readAppFile,
} from "@/lib/ipc";
import { IpcError } from "@/lib/ipc/errors";
import { OTHER_GROUP_ID } from "@/lib/ipc/types";

import { InstructionsEditor, useInstructions } from "./instructions-editor";

export type PlaceApp = (app: AppRef, groupId: string) => void;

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
          {group.id === OTHER_GROUP_ID ? null : (
            <>
              <MenuSeparator />
              <PlaceItem app={app} groupId={OTHER_GROUP_ID} onPlace={onPlace}>
                Remove from {group.name}
              </PlaceItem>
            </>
          )}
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

/** The apps of one Add app source that aren't in `group` yet, with the
 * group each is in now; `empty` shows when the source has none. */
function SourceApps({
  apps,
  empty,
  group,
  groups,
  onPlace,
}: {
  apps: RecentApp[] | undefined;
  empty: string;
  group: AppGroup;
  groups: AppGroup[];
  onPlace: PlaceApp;
}) {
  const candidates = apps?.filter((app) => app.groupId !== group.id) ?? [];
  const groupName = (id: string) => groups.find((g) => g.id === id)?.name;
  if (apps !== undefined && candidates.length === 0) {
    return (
      <MenuItem disabled>
        {apps.length === 0 ? empty : "They're all in this group"}
      </MenuItem>
    );
  }
  return candidates.map((app) => (
    <PlaceItem app={app} groupId={group.id} key={app.id} onPlace={onPlace}>
      <AppIcon id={app.id} />
      <span className="truncate">{app.name}</span>
      {app.groupId === OTHER_GROUP_ID ? null : (
        <span className="ms-auto ps-4 text-foreground-muted text-xs">
          {groupName(app.groupId)}
        </span>
      )}
    </PlaceItem>
  ));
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
  const [recent, setRecent] = useState<RecentApp[]>();
  // `null` where the OS can't list open apps; the source is hidden then.
  const [open, setOpen] = useState<RecentApp[] | null>();
  const load = useCallback((isOpen: boolean) => {
    if (isOpen) {
      listRecentApps()
        .then(setRecent)
        .catch(() => setRecent([]));
      listOpenApps()
        .then(setOpen)
        .catch(() => setOpen([]));
    }
  }, []);
  const chooseFile = useCallback(async () => {
    try {
      const path = await pickAppFile();
      if (path === null) {
        return;
      }
      const app = await readAppFile(path);
      if (app.groupId === group.id) {
        toastManager.add({
          title: `${app.name} is already in ${group.name}`,
          type: "info",
        });
        return;
      }
      onPlace(app, group.id);
    } catch (error) {
      toastManager.add({
        description: IpcError.from(error).message,
        title: "Couldn't add the app",
        type: "error",
      });
    }
  }, [group.id, group.name, onPlace]);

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
        <MenuPopup align="start">
          {open === null ? null : (
            <MenuSub>
              <MenuSubTrigger>Open apps</MenuSubTrigger>
              <MenuSubPopup className="max-h-80">
                <SourceApps
                  apps={open}
                  empty="No other apps are open"
                  group={group}
                  groups={groups}
                  onPlace={onPlace}
                />
              </MenuSubPopup>
            </MenuSub>
          )}
          <MenuSub>
            <MenuSubTrigger>Apps you've dictated into</MenuSubTrigger>
            <MenuSubPopup className="max-h-80">
              <SourceApps
                apps={recent}
                empty="Dictate into an app to add it here"
                group={group}
                groups={groups}
                onPlace={onPlace}
              />
            </MenuSubPopup>
          </MenuSub>
          <MenuSeparator />
          <MenuItem onClick={chooseFile}>Choose an app file…</MenuItem>
        </MenuPopup>
      </Menu>
    </li>
  );
}

/** The apps of one group, each with a menu to edit its instructions, move
 * or remove it, and a menu to add an app from the open apps, history or an
 * app file. */
export function GroupApps({
  appsWithInstructions,
  group,
  groups,
  onInstructionsSaved,
  onPlace,
}: {
  /** The apps that have App instructions. */
  appsWithInstructions: readonly RecentApp[];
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
          hasInstructions={appsWithInstructions.some((a) => a.id === app.id)}
          key={app.id}
          onInstructionsSaved={onInstructionsSaved}
          onPlace={onPlace}
        />
      ))}
      <AddApp group={group} groups={groups} onPlace={onPlace} />
    </ul>
  );
}

/** Other's apps that have App instructions, the only apps Other lists, so
 * their instructions stay visible and editable. */
export function OtherInstructedApps({
  apps,
  groups,
  onInstructionsSaved,
  onPlace,
  other,
}: {
  apps: readonly RecentApp[];
  groups: AppGroup[];
  onInstructionsSaved: () => void;
  onPlace: PlaceApp;
  other: AppGroup;
}): ReactNode {
  const headingId = useId();
  const listed = apps.filter((app) => app.groupId === OTHER_GROUP_ID);
  if (listed.length === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1.5">
      <h4 className="font-medium text-foreground-muted text-xs" id={headingId}>
        Apps with their own instructions
      </h4>
      <ul aria-labelledby={headingId} className="flex flex-wrap gap-1.5">
        {listed.map((app) => (
          <AppChip
            app={app}
            group={other}
            groups={groups}
            hasInstructions
            key={app.id}
            onInstructionsSaved={onInstructionsSaved}
            onPlace={onPlace}
          />
        ))}
      </ul>
    </div>
  );
}
