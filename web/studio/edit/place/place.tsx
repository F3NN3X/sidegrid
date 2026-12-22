import { type ComponentProps, type ReactNode, useEffect, useRef, useState } from "react";
import type { Box } from "../../../engine/grid/place.ts";
import type { Card } from "../../../formats/types.ts";
import { say } from "../../frame/messages.tsx";
import type { DeskApi } from "../desk/api.ts";
import { type Editing, titleOf } from "../editing.ts";
import { placeCards } from "./changes.ts";
import { move, type Placer, pull } from "./drag.ts";
import { giveUp } from "./follow.ts";
import { Edges, Ghost, TooSmall } from "./ghost.tsx";
import { useHeld } from "./keys.ts";
import { show } from "./shown.ts";
import { useTooSmall } from "./small.ts";

/** What the frame of a card does beside choosing it, and where it is while something is dragged. */
export interface Framed extends Pick<ComponentProps<"button">, "onPointerDown" | "onKeyDown"> {
  /** Where the frame is now, and the label with it. Left out: where the card lies. */
  box?: Box;
  /** What can't be seen now. The frame is still there, and keeps the focus and the pointer. */
  hides?: "label" | "both";
}

/** What moving and resizing adds to the canvas. */
export interface Placing {
  /** Asked for each card, each time the canvas is drawn. A card has been chosen before it hears of a press or a key. */
  frame?: (card: Card) => Framed;
  /** What lies over the frames, such as edges to pull and where something would go. In px of the display, times `--k`. */
  over?: ReactNode;
}

/** Moving and resizing the cards of the page, with a pointer and with keys. Nothing is changed before it is let go. */
export function usePlacing(edit: Editing, desk: DeskApi): Placing {
  const now = useRef({ edit, desk });
  now.current = { edit, desk };
  const [busy, setBusy] = useState<{ card: string; hides: Framed["hides"] }>();
  /** The cards that have just got another size, and of which nobody knows yet whether that is enough. */
  const sized = useRef(new Set<string>());
  const small = useTooSmall(desk, (id, isSmall) => {
    const card = edit.page.cards.find((one) => one.id === id);
    if (sized.current.delete(id) && isSmall && card)
      say(`${titleOf(card, edit)} is too small like this. Make it larger, or press Ctrl+Z.`);
  });
  useEffect(
    () => () => {
      giveUp();
      show(undefined);
    },
    [],
  );

  const find = (id: string) => now.current.edit.page.cards.find((card) => card.id === id);
  const put: Placer["put"] = (id, { at, others }, how) => {
    const to = [{ id, at }, ...others].filter((one) => String(find(one.id)?.at) !== String(one.at));
    if (to.length === 0) return false;
    const { file, page } = now.current.edit;
    for (const one of to) {
      const was = find(one.id)?.at;
      if (was?.[2] !== one.at[2] || was[3] !== one.at[3]) sized.current.add(one.id);
    }
    file.change(placeCards(page.id, to), how);
    return true;
  };

  const placer: Placer = {
    now: () => now.current,
    find,
    put,
    hide: (card, hides) => setBusy(card === undefined ? undefined : { card, hides }),
  };
  const { typed, letGo } = useHeld(placer);

  const { chosen, page } = edit;
  const box = chosen && desk.boxes.get(chosen.id);
  return {
    frame: (card) => ({
      hides: busy?.card === card.id ? busy.hides : undefined,
      onPointerDown: (event) => {
        letGo();
        move(placer, card.id, event);
      },
      onKeyDown: (event) => typed(card, event),
    }),
    over: (
      <>
        {page.cards.map(({ id }) => {
          const own = small.has(id) && chosen?.id !== id ? desk.boxes.get(id) : undefined;
          return own && <TooSmall key={id} box={own} />;
        })}
        {chosen && box && !busy && <Edges box={box} onPull={(side, event) => pull(placer, chosen.id, side, event)} />}
        <Ghost boxOf={desk.boxOf} />
      </>
    ),
  };
}
