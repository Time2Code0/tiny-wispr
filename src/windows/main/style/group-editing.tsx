import type { AppGroup, GroupType, WritingStyle } from "@/lib/ipc";

import { useCallback, useRef, useState } from "react";

import { MoreHorizontalIcon, PlusSignIcon } from "@hugeicons/core-free-icons";

import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogPopup,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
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
  DialogTrigger,
} from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Icon } from "@/components/ui/icon";
import { Input } from "@/components/ui/input";
import {
  Menu,
  MenuGroup,
  MenuGroupLabel,
  MenuItem,
  MenuPopup,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuTrigger,
} from "@/components/ui/menu";
import {
  Select,
  SelectItem,
  SelectPopup,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { MAX_GROUP_NAME_CHARS } from "@/lib/ipc/types";

import { GROUP_TYPES, OTHER_GROUP_ID, STYLE_ORDER, STYLES } from "./styles";

export type CreateGroup = (
  name: string,
  groupType: GroupType,
  style: WritingStyle
) => Promise<void>;
export type RenameGroup = (id: string, name: string) => Promise<void>;
export type ChangeGroupType = (id: string, groupType: GroupType) => void;
export type DeleteGroup = (id: string) => Promise<void>;

const TYPE_ORDER: GroupType[] = ["messages", "email", "writing", "developer"];
const TYPE_ITEMS = TYPE_ORDER.map((value) => ({
  label: GROUP_TYPES[value],
  value,
}));
const STYLE_ITEMS = STYLE_ORDER.map((value) => ({
  label: STYLES[value].label,
  value,
}));

const isGroupType = (value: unknown): value is GroupType =>
  typeof value === "string" && value in GROUP_TYPES;
const isStyle = (value: unknown): value is WritingStyle =>
  typeof value === "string" && value in STYLES;

const message = (caught: unknown) =>
  caught instanceof Error ? caught.message : "Couldn't save that.";

/** The problem the backend would report, found before asking it. */
function nameProblem(name: string): string | null {
  const trimmed = name.trim();
  if (!trimmed) {
    return "Enter a name for the group";
  }
  if ([...trimmed].length > MAX_GROUP_NAME_CHARS) {
    return "Use 40 characters or fewer";
  }
  return null;
}

/** A name field that shows its problem once the user tried to save. */
function useNameDraft(initial: string) {
  const [name, setName] = useState(initial);
  const [tried, setTried] = useState(false);
  const [serverError, setServerError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const change = useCallback((event: React.ChangeEvent<HTMLInputElement>) => {
    setName(event.target.value);
    setServerError(null);
  }, []);
  const reset = useCallback((next: string) => {
    setName(next);
    setTried(false);
    setServerError(null);
  }, []);
  const submit = useCallback(
    async (save: (name: string) => Promise<void>) => {
      setTried(true);
      if (nameProblem(name)) {
        return false;
      }
      setPending(true);
      try {
        await save(name);
        return true;
      } catch (caught) {
        setServerError(message(caught));
        return false;
      } finally {
        setPending(false);
      }
    },
    [name]
  );
  const problem = (tried ? nameProblem(name) : null) ?? serverError;
  return { change, name, pending, problem, reset, submit };
}

function NameField({ draft }: { draft: ReturnType<typeof useNameDraft> }) {
  return (
    <Field invalid={Boolean(draft.problem)}>
      <FieldLabel>Name</FieldLabel>
      <Input
        autoComplete="off"
        onChange={draft.change}
        type="text"
        value={draft.name}
      />
      <FieldError match>{draft.problem}</FieldError>
    </Field>
  );
}

export function NewGroup({ onCreate }: { onCreate: CreateGroup }) {
  const [open, setOpen] = useState(false);
  const [groupType, setGroupType] = useState<GroupType>("writing");
  const [style, setStyle] = useState<WritingStyle>("formal");
  const draft = useNameDraft("");
  const { reset } = draft;
  const changeOpen = useCallback(
    (next: boolean) => {
      if (next) {
        reset("");
        setGroupType("writing");
        setStyle("formal");
      }
      setOpen(next);
    },
    [reset]
  );
  const changeType = useCallback((next: unknown) => {
    if (isGroupType(next)) {
      setGroupType(next);
    }
  }, []);
  const changeStyle = useCallback((next: unknown) => {
    if (isStyle(next)) {
      setStyle(next);
    }
  }, []);
  const { submit } = draft;
  const create = useCallback(
    async (event: React.FormEvent) => {
      event.preventDefault();
      if (await submit((name) => onCreate(name, groupType, style))) {
        setOpen(false);
      }
    },
    [groupType, onCreate, style, submit]
  );
  return (
    <Dialog onOpenChange={changeOpen} open={open}>
      <DialogTrigger
        render={<Button size="sm" type="button" variant="outline" />}
      >
        <Icon aria-hidden="true" icon={PlusSignIcon} />
        New group
      </DialogTrigger>
      <DialogPopup>
        <DialogHeader>
          <DialogTitle>New app group</DialogTitle>
          <DialogDescription>
            Add apps to it from its card once it's made.
          </DialogDescription>
        </DialogHeader>
        <form className="contents" noValidate onSubmit={create}>
          <DialogPanel className="flex flex-col gap-4">
            <NameField draft={draft} />
            <div className="grid grid-cols-2 gap-3">
              <Field>
                <FieldLabel>Group type</FieldLabel>
                <Select
                  items={TYPE_ITEMS}
                  onValueChange={changeType}
                  value={groupType}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectPopup>
                    {TYPE_ITEMS.map((item) => (
                      <SelectItem key={item.value} value={item.value}>
                        {item.label}
                      </SelectItem>
                    ))}
                  </SelectPopup>
                </Select>
              </Field>
              <Field>
                <FieldLabel>Style</FieldLabel>
                <Select
                  items={STYLE_ITEMS}
                  onValueChange={changeStyle}
                  value={style}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectPopup>
                    {STYLE_ITEMS.map((item) => (
                      <SelectItem key={item.value} value={item.value}>
                        {item.label}
                      </SelectItem>
                    ))}
                  </SelectPopup>
                </Select>
              </Field>
            </div>
          </DialogPanel>
          <DialogFooter>
            <DialogClose render={<Button type="button" variant="ghost" />}>
              Cancel
            </DialogClose>
            <Button loading={draft.pending} type="submit">
              Create
            </Button>
          </DialogFooter>
        </form>
      </DialogPopup>
    </Dialog>
  );
}

function deleteDescription(group: AppGroup) {
  const count = group.apps.length;
  let apps = "It has no apps.";
  if (count === 1) {
    apps = "Its app goes to Other.";
  } else if (count > 1) {
    apps = `Its ${count} apps go to Other.`;
  }
  const back = group.builtIn
    ? " Restore built-in groups brings the group back."
    : "";
  return `${apps} Its instructions are deleted.${back}`;
}

/** The "…" menu on a group card: rename, Group type, delete. Other can
 * only change its Group type. */
export function GroupMenu({
  group,
  onDelete,
  onRename,
  onType,
}: {
  group: AppGroup;
  onDelete: DeleteGroup;
  onRename: RenameGroup;
  onType: ChangeGroupType;
}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const [renaming, setRenaming] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [deletePending, setDeletePending] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const draft = useNameDraft(group.name);
  const { reset, submit } = draft;
  const reserved = group.id === OTHER_GROUP_ID;

  const startRename = useCallback(() => {
    reset(group.name);
    setRenaming(true);
  }, [group.name, reset]);
  const startDelete = useCallback(() => {
    setDeleteError(null);
    setDeleting(true);
  }, []);
  const changeType = useCallback(
    (next: unknown) => {
      if (isGroupType(next)) {
        onType(group.id, next);
      }
    },
    [group.id, onType]
  );
  const rename = useCallback(
    async (event: React.FormEvent) => {
      event.preventDefault();
      if (await submit((name) => onRename(group.id, name))) {
        setRenaming(false);
      }
    },
    [group.id, onRename, submit]
  );
  const remove = useCallback(async () => {
    setDeletePending(true);
    try {
      await onDelete(group.id);
      setDeleting(false);
    } catch (caught) {
      setDeleteError(message(caught));
    } finally {
      setDeletePending(false);
    }
  }, [group.id, onDelete]);

  return (
    <>
      <Menu>
        <MenuTrigger
          aria-label={`More for ${group.name}`}
          ref={trigger}
          render={<Button size="icon-sm" type="button" variant="ghost" />}
        >
          <Icon aria-hidden="true" icon={MoreHorizontalIcon} />
        </MenuTrigger>
        <MenuPopup align="end">
          {reserved ? null : (
            <>
              <MenuItem onClick={startRename}>Rename</MenuItem>
              <MenuSeparator />
            </>
          )}
          <MenuGroup>
            <MenuGroupLabel>Group type</MenuGroupLabel>
            <MenuRadioGroup onValueChange={changeType} value={group.groupType}>
              {TYPE_ITEMS.map((item) => (
                <MenuRadioItem key={item.value} value={item.value}>
                  {item.label}
                </MenuRadioItem>
              ))}
            </MenuRadioGroup>
          </MenuGroup>
          {reserved ? null : (
            <>
              <MenuSeparator />
              <MenuItem onClick={startDelete} variant="destructive">
                Delete group
              </MenuItem>
            </>
          )}
        </MenuPopup>
      </Menu>
      <Dialog onOpenChange={setRenaming} open={renaming}>
        <DialogPopup finalFocus={trigger}>
          <DialogHeader>
            <DialogTitle>Rename {group.name}</DialogTitle>
          </DialogHeader>
          <form className="contents" noValidate onSubmit={rename}>
            <DialogPanel>
              <NameField draft={draft} />
            </DialogPanel>
            <DialogFooter>
              <DialogClose render={<Button type="button" variant="ghost" />}>
                Cancel
              </DialogClose>
              <Button loading={draft.pending} type="submit">
                Rename
              </Button>
            </DialogFooter>
          </form>
        </DialogPopup>
      </Dialog>
      <AlertDialog onOpenChange={setDeleting} open={deleting}>
        <AlertDialogPopup>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete {group.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              {deleteDescription(group)}
            </AlertDialogDescription>
          </AlertDialogHeader>
          {deleteError ? (
            <p className="px-6 text-destructive-foreground text-sm">
              {deleteError}
            </p>
          ) : null}
          <AlertDialogFooter>
            <AlertDialogClose render={<Button type="button" variant="ghost" />}>
              Cancel
            </AlertDialogClose>
            <Button
              loading={deletePending}
              onClick={remove}
              type="button"
              variant="destructive"
            >
              Delete
            </Button>
          </AlertDialogFooter>
        </AlertDialogPopup>
      </AlertDialog>
    </>
  );
}
