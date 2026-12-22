import type { ReactNode } from "react";
import type { Editing } from "../editing.ts";
import { SeveralPanel } from "../several/panel.tsx";
import { PagePanel } from "./page.tsx";
import { CardPanel } from "./panel.tsx";

/** The panel on the right: the settings of the card that is chosen, what all have in common when it is several, or else of the page. */
export function detailsOf(edit: Editing): ReactNode {
  if (edit.picked.length > 1) return <SeveralPanel edit={edit} />;
  return edit.chosen ? <CardPanel edit={edit} card={edit.chosen} /> : <PagePanel edit={edit} />;
}
