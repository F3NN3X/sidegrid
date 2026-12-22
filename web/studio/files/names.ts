// What files and what is in them are called. Pure.

export const MINE = "mine/";
/** As long as the name people see can be. */
export const LONGEST = 60;

/** A name for the folder, made from the title, that no other one has. `what` it is called when the title gives none. */
export function idFor(title: string, taken: ReadonlySet<string>, what: string): string {
  const words =
    title
      .normalize("NFD")
      .toLowerCase()
      .match(/[a-z0-9]+/g) ?? [];
  const front = words.join("-").slice(0, 40).replace(/-$/, "") || what;
  // Windows has no folder with one of these names.
  return nextId(/^(con|prn|aux|nul|com\d|lpt\d)$/.test(front) ? `${what}-${front}` : front, taken);
}

/** This one, or the first with a number after it that is free. */
export function nextId(name: string, taken: ReadonlySet<string>): string {
  for (let n = 1; ; n++) {
    const id = n === 1 ? name : `${name.slice(0, 44).replace(/-$/, "")}-${n}`;
    if (!taken.has(id)) return id;
  }
}
