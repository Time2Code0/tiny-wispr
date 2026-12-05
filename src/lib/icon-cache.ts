/** Remembers each app's icon, or that it has none, by lowercased app id, so
 * `load` runs once per app while the window is open. */
export function createIconCache(load: (id: string) => Promise<string | null>) {
  const icons = new Map<string, Promise<string | null>>();
  return (id: string): Promise<string | null> => {
    const key = id.trim().toLowerCase();
    let icon = icons.get(key);
    if (!icon) {
      icon = load(id).catch(() => null);
      icons.set(key, icon);
    }
    return icon;
  };
}
