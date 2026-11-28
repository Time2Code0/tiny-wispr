import type { GroupType, WritingStyle } from "@/lib/ipc";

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

/** Mirrors `tw_core::groups::OTHER_GROUP_ID`. */
export const OTHER_GROUP_ID = "other";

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
