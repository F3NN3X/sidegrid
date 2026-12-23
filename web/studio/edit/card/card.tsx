import type { ReactNode } from "react";
import type { Editing } from "../editing.ts";
import { isRail } from "../pinned/items.ts";
import { LayerPanel, RailPanel } from "../pinned/panel.tsx";
import { SeveralPanel } from "../several/panel.tsx";
import { PagePanel } from "./page.tsx";
import { CardPanel } from "./panel.tsx";

/** The panel on the right: the settings of the card that is chosen, what all have in common when it is several, or else of the page or of all that is pinned. */
export function detailsOf(edit: Editing): ReactNode {
  if (edit.picked.length > 1) return <SeveralPanel edit={edit} />;
  const { chosen, isLayer } = edit;
  if (!chosen) return isLayer ? <LayerPanel edit={edit} /> : <PagePanel edit={edit} />;
  return isRail(chosen) ? <RailPanel edit={edit} card={chosen} /> : <CardPanel edit={edit} card={chosen} />;
}
