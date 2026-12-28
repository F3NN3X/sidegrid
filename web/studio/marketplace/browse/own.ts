// The user's own lists on Themely: what they like, what they downloaded and what they bought. Pure.
import type { WireMarketAccount } from "../../../formats/types.ts";
import { SORTS, type Sort } from "./find.ts";

export const LISTS = [
  { value: "all", title: "All" },
  { value: "favorites", title: "Favourites" },
  { value: "downloads", title: "My downloads" },
  { value: "bought", title: "Purchases" },
] as const;
export type Of = (typeof LISTS)[number]["value"];
export type Own = Exclude<Of, "all">;

/** The ids in one of them, the newest first when Themely says that. Undefined: they aren't known. */
export function idsOf(own: Own, account: WireMarketAccount | undefined): readonly string[] | undefined {
  if (own === "bought") return account?.asked === undefined ? undefined : account.packages;
  return account?.library?.[own];
}

const by = (...some: Sort[]) => SORTS.filter(({ value }) => some.includes(value));

/** The orders there are for a list. It is in the first of them until the user chooses. */
export function sortsOf(of: Of): readonly { value: Sort; title: string }[] {
  if (of === "all") return SORTS;
  // When something was bought Themely doesn't say.
  if (of === "bought") return [...by("newest"), ...by("downloads", "rating", "name")];
  const latest = { value: "latest", title: of === "favorites" ? "Recently added" : "Recently downloaded" } as const;
  return [latest, ...by("downloads", "rating", "newest", "name")];
}
