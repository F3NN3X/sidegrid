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
