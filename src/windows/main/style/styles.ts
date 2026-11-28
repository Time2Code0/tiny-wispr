import type { AppGroup, GroupType, WritingStyle } from "@/lib/ipc";

export const GROUP_TYPES: Record<GroupType, string> = {
  developer: "Developer",
  email: "Email",
  messages: "Messages",
  writing: "Writing",
};

export const STYLES: Record<
  WritingStyle,
  { description: string; label: string }
> = {
  casual: { description: "Capitals, lighter punctuation.", label: "Casual" },
  excited: {
    description: "More exclamation marks.",
    label: "Excited!",
  },
  formal: { description: "Capitals and full punctuation.", label: "Formal." },
  veryCasual: {
    description: "No capitals, lighter punctuation.",
    label: "very casual",
  },
};

/** Every Style can be chosen in every group. */
export const STYLE_ORDER: readonly WritingStyle[] = [
  "formal",
  "casual",
  "veryCasual",
  "excited",
];

const SHOWN_APPS = 4;

/** "Slack, Microsoft Teams, Mattermost, Zulip and 4 more." */
export function appsSummary(group: AppGroup): string {
  if (group.apps.length === 0) {
    return "Every app that isn't in another group.";
  }
  const names = group.apps.map((app) => app.name);
  if (names.length <= SHOWN_APPS) {
    const last = names.pop();
    return names.length > 0 ? `${names.join(", ")} and ${last}.` : `${last}.`;
  }
  const more = names.length - SHOWN_APPS;
  return `${names.slice(0, SHOWN_APPS).join(", ")} and ${more} more.`;
}

/** "Sounds good, let's meet at noon" as each style writes it in a group of
 * `groupType`. */
export function styleSample(style: WritingStyle, groupType: GroupType): string {
  const end = groupType === "messages" ? "" : ".";
  switch (style) {
    case "formal":
      return "Sounds good. Let's meet at noon.";
    case "casual":
      return `Sounds good, let's meet at noon${end}`;
    case "veryCasual":
      return "sounds good, let's meet at noon";
    case "excited":
      return "Sounds good, let's meet at noon!";
    default:
      return style satisfies never;
  }
}
