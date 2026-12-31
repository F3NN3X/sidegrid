const PARTS = ["alerts", "scenes", "island", "history", "pages"] as const;

/** Which part of Rules an address is about, and what comes after it. Without one it is that of the pages. Pure. */
export function partOf([first, ...rest]: readonly string[]): { part: (typeof PARTS)[number]; rest: string[] } {
  return { part: PARTS.find((one) => one === first) ?? "pages", rest };
}
