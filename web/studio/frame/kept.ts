/** What this PC remembers of how the studio is laid out. It is never needed: without it everything is as at the start. */
export function kept(name: string): string | null {
  try {
    return localStorage.getItem(`studio.${name}`);
  } catch {
    return null;
  }
}

export function keep(name: string, value: string) {
  try {
    localStorage.setItem(`studio.${name}`, value);
  } catch {
    // It just isn't remembered.
  }
}

/** How many of a list are remembered. */
const MOST = 40;

/** What was added to this list, the oldest first. */
export function keptList(name: string): string[] {
  try {
    const all: unknown = JSON.parse(kept(name) ?? "[]");
    return Array.isArray(all) ? all.filter((one) => typeof one === "string") : [];
  } catch {
    return [];
  }
}

export function addKept(name: string, more: readonly string[]) {
  const before = keptList(name);
  const next = [...new Set([...before, ...more])].slice(-MOST);
  if (next.length !== before.length || next.some((one, i) => one !== before[i])) keep(name, JSON.stringify(next));
}
