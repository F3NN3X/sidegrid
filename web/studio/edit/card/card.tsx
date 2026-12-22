import type { ReactNode } from "react";
import type { Editing } from "../editing.ts";

/**
 * The panel on the right goes here: the settings of the card that is chosen, or else of the page. Until then it is undefined, and there is
 * no panel. It is given back as details (ui/details.tsx).
 */
export function detailsOf(_edit: Editing): ReactNode {
  return undefined;
}
