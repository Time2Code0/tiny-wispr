import { useEffect, useState } from "react";

import { createIconCache } from "@/lib/icon-cache";
import { appIcon } from "@/lib/ipc";

const iconFor = createIconCache(appIcon);

/** The icon of app `id` as a `data:` URL; `null` while it loads and when the
 * app has none. */
export function useAppIcon(id: string): string | null {
  const [icon, setIcon] = useState<{ id: string; url: string | null }>();
  useEffect(() => {
    let current = true;
    iconFor(id).then((url) => {
      if (current) {
        setIcon({ id, url });
      }
    });
    return () => {
      current = false;
    };
  }, [id]);
  return icon?.id === id ? icon.url : null;
}
