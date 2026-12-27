// Which of its arrangements a widget has on a card. Its room and its settings decide, never a value that changes.
import type { Element, Heading, Widget } from "../formats/types";
import { type Get, holds } from "./logic/condition";
import { filled } from "./logic/filled";
import { own } from "./own";
import type { Names, Placed } from "./values/names";
import type { Look } from "./values/readers";

export interface Arranged {
  name: string;
  spec: Element;
}

/** The first that fits counts. A card can name one itself. */
export function arrange(widget: Widget, card: Placed, room: Room, names: Names, look: Look): Arranged | undefined {
  const named = (name: string | undefined): Arranged | undefined => {
    const spec = name === "view" ? widget.view : name && own(widget.layouts, name);
    return spec ? { name: name as string, spec } : undefined;
  };
  const get: Get = (name) => names.get(names.whole(name)(look), look);
  const pick = widget.pick?.find(({ below, rail, if: when }) => {
    const isBelow = !below || (room.width < (below.width ?? Infinity) && room.height < (below.height ?? Infinity));
    return (
      isBelow &&
      (!rail || rail === room.rail) &&
      (!when ||
        holds(
          filled(when, (text) => names.whole(text)(look), get),
          get,
        ))
    );
  });
  return named(card.layout) ?? named(pick?.use) ?? named("view");
}

interface Room {
  width: number;
  height: number;
  /** It stands on a rail, and how that runs. */
  rail?: "across" | "down";
}

/** The title line of an arrangement, which is where a card's own title and icon go. */
export function headingOf(spec: Element): Heading | undefined {
  if ("heading" in spec) return spec;
  const inside = "col" in spec ? spec.col : "row" in spec ? spec.row : [];
  for (const one of inside) {
    const found = headingOf(one);
    if (found) return found;
  }
  return undefined;
}
