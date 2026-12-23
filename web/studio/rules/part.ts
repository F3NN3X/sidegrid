/**
 * Which part of Rules an address is about. One from before there were parts begins with the screen: `#rules/desk/main`. A screen that is
 * called as a part is has `pages/` in front of it, as every link has. Pure.
 */
export function partOf([first, ...rest]: readonly string[]): { part: "pages" | "alerts" | "island"; rest: string[] } {
  if (first === "alerts" || first === "pages" || first === "island") return { part: first, rest };
  return { part: "pages", rest: first === undefined ? [] : [first, ...rest] };
}
