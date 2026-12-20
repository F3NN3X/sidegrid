// The names this browser's storage used before Sidegrid, by prefix, and the ones they go by now. A value is read under its
// old name once and then lives under the new one: nothing writes an old name.
const RENAMED: readonly (readonly [old: string, now: string])[] = [
  ["infopanel-dashboard:", "sidegrid:"],
  ["infopanel-studio:", "sidegrid:"],
  ["infopanel.studio.", "sidegrid:"],
  ["ips.qa.", "sidegrid.qa."],
];

/** The name a key an older version stored goes by now; null when it is not an old name. */
export function renamedKey(key: string): string | null {
  const rule = RENAMED.find(([old]) => key.startsWith(old));
  return rule ? rule[1] + key.slice(rule[0].length) : null;
}

/**
 * Moves what an older version stored under an old name to the new one, and removes the old. A value already under the
 * new name is kept: it is the newer of the two. Called by each module that owns a key, before it reads one, so every page
 * moves them whichever it is; the second call finds nothing to move.
 */
export function moveOldKeys(storage: Storage | undefined = typeof localStorage === "undefined" ? undefined : localStorage): void {
  let keys: string[];
  try {
    keys = storage ? Object.keys(storage) : [];
  } catch {
    return; // Storage is blocked: there is nothing to read under either name.
  }
  for (const key of keys) {
    const now = renamedKey(key);
    if (now) move(storage as Storage, key, now);
  }
}

function move(storage: Storage, old: string, now: string): void {
  const value = storage.getItem(old);
  // (removed before the copy is written: a config near the quota has no room for two)
  storage.removeItem(old);
  if (value === null || storage.getItem(now) !== null) return;
  try {
    storage.setItem(now, value);
  } catch {
    try {
      storage.setItem(old, value); // No room under the new name: it stays where it was, for the next page to move.
    } catch {
      // Lost, as a value is when storage has no room for it.
    }
  }
}
