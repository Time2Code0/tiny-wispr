import type {
  AppGroup,
  AppRef,
  CleanupLevel,
  GroupType,
  RecentApp,
  StyleExample,
  WritingStyle,
} from "@/lib/ipc";

import { useCallback, useEffect, useId, useState } from "react";

import { CleanupLevelCards } from "@/components/cleanup-level-cards";
import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogPopup,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectItem,
  SelectPopup,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useIpcQuery } from "@/hooks/use-ipc-query";
import {
  createAppGroup,
  deleteAppGroup,
  listAppGroups,
  listAppInstructions,
  listModels,
  placeApp,
  restoreDefaultGroups,
  testPolish,
  updateAppGroup,
} from "@/lib/ipc";

import { Page, Section } from "../page";
import { hashFor } from "../route";
import {
  GroupApps,
  OtherInstructedApps,
  type PlaceApp,
} from "../style/group-apps";
import {
  type ChangeGroupType,
  type CreateGroup,
  type DeleteGroup,
  GroupMenu,
  NewGroup,
  type RenameGroup,
} from "../style/group-editing";
import { GroupInstructions } from "../style/group-instructions";
import {
  GROUP_TYPES,
  OTHER_GROUP_ID,
  STYLE_ORDER,
  STYLES,
  styleSample,
} from "../style/styles";
import { WriteIn } from "../style/write-in";
import { YourInstructions } from "../style/your-instructions";
import { useSavedSettings } from "../use-saved-settings";

const SAVED_MS = 2000;
const MODELS_EVENTS = ["models:changed"] as const;

const GROUPS_EVENTS = ["settings:changed"] as const;
const NO_APPS: readonly RecentApp[] = [];

const STYLE_ITEMS = STYLE_ORDER.map((value) => ({
  label: STYLES[value].label,
  value,
}));

const isStyle = (value: unknown): value is WritingStyle =>
  typeof value === "string" && value in STYLES;

function GroupCard({
  appsWithInstructions,
  group,
  groups,
  onChange,
  onDelete,
  onInstructionsSaved,
  onPlace,
  onProjectNames,
  onRename,
  onType,
}: {
  appsWithInstructions: readonly RecentApp[];
  group: AppGroup;
  groups: AppGroup[];
  onChange: (id: string, style: WritingStyle) => void;
  onDelete: DeleteGroup;
  onInstructionsSaved: () => void;
  onPlace: PlaceApp;
  onProjectNames: (id: string, on: boolean) => void;
  onRename: RenameGroup;
  onType: ChangeGroupType;
}) {
  const projectNamesId = useId();
  const changeProjectNames = useCallback(
    (on: boolean) => onProjectNames(group.id, on),
    [group.id, onProjectNames]
  );
  const change = useCallback(
    (next: unknown) => {
      if (isStyle(next)) {
        onChange(group.id, next);
      }
    },
    [group.id, onChange]
  );
  return (
    <li className="flex flex-col gap-3 rounded-xl border bg-background px-4 py-3">
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-2">
          <h3 className="truncate font-medium text-foreground text-sm">
            {group.name}
          </h3>
          <Badge size="sm" variant="secondary">
            {GROUP_TYPES[group.groupType]}
          </Badge>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <Select
            items={STYLE_ITEMS}
            onValueChange={change}
            value={group.style}
          >
            <SelectTrigger
              aria-label={`Style for ${group.name}`}
              className="w-40"
              size="sm"
            >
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
          <GroupMenu
            group={group}
            onDelete={onDelete}
            onRename={onRename}
            onType={onType}
          />
        </div>
      </div>
      <p className="font-redaction text-base text-foreground">
        {styleSample(group.style, group.groupType)}
      </p>
      {group.groupType === "developer" ? (
        <div className="flex items-start justify-between gap-3">
          <div className="flex min-w-0 flex-col gap-0.5">
            <label
              className="font-medium text-foreground text-sm"
              htmlFor={projectNamesId}
            >
              Use project file names
            </label>
            <p
              className="text-pretty text-foreground-muted text-xs"
              id={`${projectNamesId}-description`}
            >
              Spells spoken file names like the files in the folder you're
              working in. Only file names are read.
            </p>
          </div>
          <Switch
            aria-describedby={`${projectNamesId}-description`}
            checked={group.useProjectNames}
            id={projectNamesId}
            onCheckedChange={changeProjectNames}
          />
        </div>
      ) : null}
      <WriteIn group={group} />
      {group.id === OTHER_GROUP_ID ? (
        <>
          <p className="text-pretty text-foreground-muted text-xs">
            Every app that isn't in another group.
          </p>
          <OtherInstructedApps
            apps={appsWithInstructions}
            groups={groups}
            onInstructionsSaved={onInstructionsSaved}
            onPlace={onPlace}
            other={group}
          />
        </>
      ) : (
        <GroupApps
          appsWithInstructions={appsWithInstructions}
          group={group}
          groups={groups}
          onInstructionsSaved={onInstructionsSaved}
          onPlace={onPlace}
        />
      )}
      <div className="border-t pt-2">
        <GroupInstructions group={group} />
      </div>
    </li>
  );
}

function RestoreGroups({ onRestore }: { onRestore: () => Promise<void> }) {
  const [open, setOpen] = useState(false);
  const [pending, setPending] = useState(false);
  const restore = useCallback(async () => {
    setPending(true);
    try {
      await onRestore();
      setOpen(false);
    } finally {
      setPending(false);
    }
  }, [onRestore]);
  return (
    <AlertDialog onOpenChange={setOpen} open={open}>
      <AlertDialogTrigger
        render={<Button size="sm" type="button" variant="ghost" />}
      >
        Restore default groups
      </AlertDialogTrigger>
      <AlertDialogPopup>
        <AlertDialogHeader>
          <AlertDialogTitle>Restore default groups?</AlertDialogTitle>
          <AlertDialogDescription>
            Built-in groups come back with their original names and settings,
            and apps you moved between them go back where they started. Your own
            groups stay, with every app you put in them.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogClose render={<Button type="button" variant="ghost" />}>
            Cancel
          </AlertDialogClose>
          <Button loading={pending} onClick={restore} type="button">
            Restore
          </Button>
        </AlertDialogFooter>
      </AlertDialogPopup>
    </AlertDialog>
  );
}

function TryIt({ groups }: { groups: AppGroup[] }) {
  const inputId = useId();
  const [text, setText] = useState("");
  const [groupId, setGroupId] = useState(groups[0]?.id ?? "other");
  const [result, setResult] = useState<StyleExample | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  const changeText = useCallback(
    (event: React.ChangeEvent<HTMLTextAreaElement>) =>
      setText(event.target.value),
    []
  );
  const changeGroup = useCallback((next: unknown) => {
    if (typeof next === "string") {
      setGroupId(next);
    }
  }, []);
  const groupItems = groups.map((group) => ({
    label: group.name,
    value: group.id,
  }));
  const run = useCallback(
    async (event: React.FormEvent) => {
      event.preventDefault();
      if (!text.trim()) {
        return;
      }
      setPending(true);
      setError(null);
      try {
        setResult(await testPolish(text, groupId));
      } catch (caught) {
        setResult(null);
        setError(
          caught instanceof Error ? caught.message : "Couldn't try that."
        );
      } finally {
        setPending(false);
      }
    },
    [groupId, text]
  );

  return (
    <Section
      description="Type something the way you'd say it and see what Tiny Wispr would write."
      title="Try it"
    >
      <form className="flex flex-col gap-3" onSubmit={run}>
        <label className="sr-only" htmlFor={inputId}>
          What you'd say
        </label>
        <Textarea
          id={inputId}
          onChange={changeText}
          placeholder="um so can we move the call to friday i think that works better"
          rows={3}
          value={text}
        />
        <div className="flex items-center justify-between gap-3">
          <Select
            items={groupItems}
            onValueChange={changeGroup}
            value={groupId}
          >
            <SelectTrigger aria-label="Write it as" className="w-56" size="sm">
              <SelectValue />
            </SelectTrigger>
            <SelectPopup>
              {groupItems.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectPopup>
          </Select>
          <Button
            disabled={!text.trim()}
            loading={pending}
            size="sm"
            type="submit"
          >
            Try it
          </Button>
        </div>
      </form>
      <div aria-live="polite">
        {result === null ? null : (
          <div className="flex flex-col gap-1.5 rounded-xl border bg-background-muted px-4 py-3">
            <p className="whitespace-pre-wrap text-foreground text-sm">
              {result.text}
            </p>
            <p className="text-foreground-muted text-xs">
              Written for {result.groupName}, {STYLES[result.style].label}
            </p>
          </div>
        )}
        {error ? (
          <p className="text-destructive-foreground text-sm">{error}</p>
        ) : null}
      </div>
    </Section>
  );
}

export function StylePage() {
  const { settings, save } = useSavedSettings();
  const models = useIpcQuery(listModels, MODELS_EVENTS);
  const groups = useIpcQuery(listAppGroups, GROUPS_EVENTS);
  const instructedApps = useIpcQuery(listAppInstructions, GROUPS_EVENTS);
  const [saved, setSaved] = useState(0);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    if (saved === 0) {
      return;
    }
    const timer = setTimeout(() => setSaved(0), SAVED_MS);
    return () => clearTimeout(timer);
  }, [saved]);

  const changeLevel = useCallback(
    (cleanupLevel: CleanupLevel) => save({ cleanupLevel }),
    [save]
  );
  const saveGroups = useCallback(async (change: () => Promise<unknown>) => {
    try {
      await change();
      setSaveError(null);
      setSaved(Date.now());
    } catch (caught) {
      setSaveError(
        caught instanceof Error ? caught.message : "Couldn't save that."
      );
    }
  }, []);
  const changeStyle = useCallback(
    (id: string, style: WritingStyle) =>
      saveGroups(() => updateAppGroup(id, { style })),
    [saveGroups]
  );
  const changeProjectNames = useCallback(
    (id: string, useProjectNames: boolean) =>
      saveGroups(() => updateAppGroup(id, { useProjectNames })),
    [saveGroups]
  );
  const place = useCallback(
    (app: AppRef, groupId: string) =>
      saveGroups(() => placeApp({ id: app.id, name: app.name }, groupId)),
    [saveGroups]
  );
  const restore = useCallback(
    () => saveGroups(restoreDefaultGroups),
    [saveGroups]
  );
  const changeType = useCallback<ChangeGroupType>(
    (id, groupType: GroupType) =>
      saveGroups(() => updateAppGroup(id, { groupType })),
    [saveGroups]
  );
  // The dialogs show their own errors, so these throw.
  const create = useCallback<CreateGroup>(async (name, groupType, style) => {
    await createAppGroup(name, groupType, style);
    setSaveError(null);
    setSaved(Date.now());
  }, []);
  const rename = useCallback<RenameGroup>(async (id, name) => {
    await updateAppGroup(id, { name });
    setSaveError(null);
    setSaved(Date.now());
  }, []);
  const remove = useCallback<DeleteGroup>(async (id) => {
    await deleteAppGroup(id);
    setSaveError(null);
    setSaved(Date.now());
  }, []);

  if (!settings) {
    return <Page title="Style" />;
  }

  const languageModel = models.data?.find(
    (m) =>
      m.kind === "language" &&
      m.id === settings.llmModel &&
      m.status.state === "downloaded"
  );
  const hasLanguageModel = models.data?.some(
    (m) => m.kind === "language" && m.status.state === "downloaded"
  );
  let instructionsUnused: string | null = null;
  if (settings.cleanupLevel === "none") {
    instructionsUnused = "Not used while Auto cleanup is None.";
  } else if (models.data && !languageModel) {
    instructionsUnused = "Used once you choose a language model.";
  }

  return (
    <Page
      description="How Tiny Wispr tidies up what you say before it pastes it."
      title="Style"
    >
      <Section
        description="How much Tiny Wispr changes your words."
        title="Auto cleanup"
      >
        <CleanupLevelCards
          onValueChange={changeLevel}
          value={settings.cleanupLevel}
        />
        {models.data && !languageModel ? (
          <p className="text-pretty text-foreground-muted text-sm">
            Light uses built-in rules. Medium needs a language model.{" "}
            <a
              className="text-foreground underline underline-offset-2"
              href={hashFor("models")}
            >
              {hasLanguageModel ? "Choose one in Models" : "Get one in Models"}
            </a>
          </p>
        ) : null}
      </Section>

      <YourInstructions unused={instructionsUnused} />

      <Section
        action={
          <div className="flex items-center gap-3">
            <span aria-live="polite" className="text-foreground-muted text-xs">
              {saved ? "Saved" : ""}
            </span>
            <RestoreGroups onRestore={restore} />
            <NewGroup onCreate={create} />
          </div>
        }
        description="Each app group has its own style. Tiny Wispr uses the group of the app you're dictating into, or Other. Click an app to move it to another group."
        title="App groups"
      >
        {groups.data ? (
          <ul className="flex flex-col gap-2">
            {groups.data.map((group) => (
              <GroupCard
                appsWithInstructions={instructedApps.data ?? NO_APPS}
                group={group}
                groups={groups.data ?? []}
                key={group.id}
                onChange={changeStyle}
                onDelete={remove}
                onInstructionsSaved={instructedApps.refetch}
                onPlace={place}
                onProjectNames={changeProjectNames}
                onRename={rename}
                onType={changeType}
              />
            ))}
          </ul>
        ) : null}
        {saveError ? (
          <p className="text-destructive-foreground text-sm">{saveError}</p>
        ) : null}
      </Section>

      {groups.data ? <TryIt groups={groups.data} /> : null}
    </Page>
  );
}
