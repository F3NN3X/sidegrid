// Moving several cards with the arrow keys, as they lie to each other: one cell on where there is room, and else held over what is in
// their way, until Enter lets them go there.
import { type KeyboardEvent, useRef } from "react";
import { flushSync } from "react-dom";
import type { Card } from "../../../formats/types.ts";
import { same } from "../../files/parts.ts";
import { isKey } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import type { Placer } from "./drag.ts";
import { groundOf } from "./ground.ts";
import { KEYS } from "./keys.ts";
import { type AllLand, dropAll, type Point, seekAll } from "./rules.ts";
import { show, shownAll } from "./shown.ts";

export function useHeldAll({ now, putAll, hide }: Placer) {
  const held = useRef<{ by: Point; lands: AllLand }>(undefined);
  const letGo = () => {
    if (!held.current) return;
    held.current = undefined;
    show(undefined);
    hide();
    say("");
  };
  const hold = (ids: readonly string[], at: NonNullable<typeof held.current>, target: EventTarget) => {
    // Back where they lie.
    if (at.by.x === 0 && at.by.y === 0) return letGo();
    if (!held.current) {
      hide(ids, "label");
      target.addEventListener("blur", letGo, { once: true });
    }
    held.current = at;
    const shown = shownAll(now().edit, at.lands);
    show(shown);
    say(`${shown.words || "They have room here"}. Enter does it, Escape doesn't.`);
  };

  const typed = (cards: readonly Card[], event: KeyboardEvent) => {
    const { edit, desk } = now();
    const ids = cards.map(({ id }) => id);
    const to = isKey(event, "move") || isKey(event, "resize") ? KEYS[event.key] : undefined;
    const own = held.current;
    const ground = groundOf(edit, desk);
    if (own && (isKey(event, "drop") || isKey(event, "keep"))) {
      event.preventDefault();
      if (isKey(event, "keep")) return flushSync(letGo);
      // Somebody else can have changed the page since it was said what this does: then that is said first.
      const lands = dropAll(ground, ids, own.by);
      if (lands.kind !== "no" && !same(lands, own.lands)) return hold(ids, { ...own, lands }, event.currentTarget);
      flushSync(letGo);
      if (lands.kind === "no") say(`${lands.why}.`);
      else putAll([...lands.to, ...lands.others]);
      return;
    }
    if (!to) {
      if (event.key !== "Shift") letGo();
      return;
    }
    event.preventDefault();
    if (isKey(event, "resize")) return say("Choose one widget to make it larger or smaller.");
    const found = seekAll(ground, ids, to, own?.by);
    if (typeof found === "string") return say(`${found}.`);
    const isNext = Math.abs(found.by.x) + Math.abs(found.by.y) === 1;
    if (own || !isNext || found.lands.kind !== "free") return hold(ids, found, event.currentTarget);
    putAll(found.lands.to, { as: `move ${ids.join(" ")}` });
  };
  return { typed, letGo };
}
