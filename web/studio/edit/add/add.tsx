import type { ReactNode } from "react";
import type { DeskApi } from "../desk/api.ts";
import type { Editing } from "../editing.ts";

/** Adding to the page goes here: its button is the first of Edit's tools, in the bottom left. Until then there is none. */
export function Add(_: { edit: Editing; desk: DeskApi }): ReactNode {
  return null;
}
