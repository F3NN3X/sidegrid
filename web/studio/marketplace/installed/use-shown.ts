// How the installed packages are looked at. The view and the order are of this PC. What is looked for is gone with the section.
import { useState } from "react";
import { keep, kept } from "../../frame/kept.ts";
import { SORTS, type Sort } from "./find.ts";

export const VIEWS = [
  { value: "grid", title: "Grid" },
  { value: "list", title: "List" },
  { value: "details", title: "Details" },
] as const;
export type View = (typeof VIEWS)[number]["value"];

export function useShown() {
  const [view, setView] = useState<View>(VIEWS.find(({ value }) => value === kept("packages.view"))?.value ?? "grid");
  const [sort, setSort] = useState<Sort>(SORTS.find(({ value }) => value === kept("packages.order"))?.value ?? "name");
  const [typed, setTyped] = useState("");
  /** One of KINDS. Undefined: all of them. */
  const [kind, setKind] = useState<string>();
  return {
    view,
    sort,
    typed,
    kind,
    setTyped,
    setKind,
    /** Nothing is looked for any more. */
    setAll: () => {
      setTyped("");
      setKind(undefined);
    },
    setView: (next: View) => {
      setView(next);
      keep("packages.view", next);
    },
    setSort: (next: Sort) => {
      setSort(next);
      keep("packages.order", next);
    },
  };
}
export type Shown = ReturnType<typeof useShown>;
