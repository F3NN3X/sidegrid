// Moving and resizing with the arrow keys. A card goes one cell on where there is room. Where there is none it is held over what is in its
// way, as a pointer would hold it, and Enter lets it go there.
import { type KeyboardEvent, useRef } from "react";
import { flushSync } from "react-dom";
import type { Card } from "../../../formats/types.ts";
import { goesOut } from "../../draw/cards.ts";
import { same } from "../../files/parts.ts";
import { isKey } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import type { Placer } from "./drag.ts";
import { groundOf } from "./ground.ts";
import { drop, type Held, moved, resize, type Side, seek } from "./rules.ts";
import { show, shownOf } from "./shown.ts";

export const KEYS: Record<string, Side> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "above",
  ArrowDown: "below",
};
const FAR = "That is as far as it goes.";

/** What the chosen card does with a key, and how to let go of what the keys hold. */
export function useHeld({ now, put, hide }: Placer) {
  const held = useRef<Held>(undefined);
  const letGo = () => {
    if (!held.current) return;
    held.current = undefined;
    show(undefined);
    hide();
    // What Enter would do isn't so any more.
    say("");
  };

  /** Holds a card where the keys brought it, and says what Enter would do. */
  const hold = (card: Card, at: Held, by: EventTarget) => {
    // Back where it lies.
    if (at.lands.at === card.at) return letGo();
    if (!held.current) {
      hide(card.id, "label");
      by.addEventListener("blur", letGo, { once: true });
    }
    held.current = at;
    const shown = shownOf(now().edit, at.lands, [card.at[2], card.at[3]]);
    show(shown);
    say(`${shown.words || "It has room here"}. Enter does it, Escape doesn't.`);
  };

  const typed = (card: Card, event: KeyboardEvent) => {
    const { edit, desk } = now();
    const to = isKey(event, "move") || isKey(event, "resize") ? KEYS[event.key] : undefined;
    const own = held.current;
    if (own && (isKey(event, "drop") || isKey(event, "keep"))) {
      event.preventDefault();
      if (isKey(event, "drop")) {
        // Somebody else can have changed the page since it was said what this does: then that is said first.
        const lands = drop(groundOf(edit, desk), own.point, { card: card.id, size: [card.at[2], card.at[3]] });
        if (lands.kind !== "no" && !same(lands, own.lands)) return hold(card, { ...own, lands }, event.currentTarget);
        flushSync(letGo);
        return lands.kind === "no" ? say(`${lands.why}.`) : put(card.id, lands);
      }
      return flushSync(letGo);
    }
    if (!to) {
      // Whatever else is done now, it isn't about what is held.
      if (event.key !== "Shift") letGo();
      return;
    }
    event.preventDefault();
    const ground = groundOf(edit, desk);
    if (isKey(event, "resize")) {
      letGo();
      const by = to === "right" || to === "below" ? 1 : -1;
      const pulled = resize(ground, card, to === "left" || to === "right" ? "right" : "below", by);
      if (!put(card.id, pulled, { as: `size ${card.id}` })) say(pulled.why ? `${pulled.why}.` : FAR);
      return;
    }
    const at = moved(card.at, to);
    if (!own && goesOut(ground, at, card.at)) return say(FAR);
    const found = seek(ground, card, to, own);
    if (typeof found === "string") return say(`${found}.`);
    if (found) return hold(card, found, event.currentTarget);
    put(card.id, { at, others: [] }, { as: `move ${card.id}` });
  };
  return { typed, letGo };
}
