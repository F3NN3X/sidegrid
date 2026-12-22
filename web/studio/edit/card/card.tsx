import type { ReactNode } from "react";
import type { Editing } from "../editing.ts";
import { PagePanel } from "./page.tsx";
import { CardPanel } from "./panel.tsx";

/** The panel on the right: the settings of the card that is chosen, or else of the page. */
export function detailsOf(edit: Editing): ReactNode {
  return edit.chosen ? <CardPanel edit={edit} card={edit.chosen} /> : <PagePanel edit={edit} />;
}
