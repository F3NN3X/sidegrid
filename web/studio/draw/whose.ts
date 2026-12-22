import type { Around } from "./around.ts";

/** Whose a widget, a theme or a screen is, in words, by its name such as `mine/desk`. */
export function whoseIs(name: string, { packages }: Pick<Around, "packages">): string {
  const [from = ""] = name.split("/");
  if (from === "mine") return "Yours";
  if (from === "sidegrid") return "Of Sidegrid";
  // Such a package is called as what is in it.
  if (from.startsWith("shared.")) return "From a file you opened";
  return `From ${packages[from] ?? from}`;
}
