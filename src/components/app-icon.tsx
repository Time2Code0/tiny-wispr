import { cn } from "cn";

import { useAppIcon } from "@/hooks/use-app-icon";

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
