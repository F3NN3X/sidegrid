import { type RefObject, useEffect, useMemo } from "react";
import { place } from "../../../engine/grid/place.ts";
import type { Card } from "../../../formats/types.ts";
import { smallOn } from "../../draw/arrange/small.ts";
import { type Editing, titleOf } from "../editing.ts";
import { styleOf } from "../place/ghost.tsx";
import { useTooSmall } from "../place/small.ts";
import styles from "./shapes.module.css";
import type { Shape } from "./sizes.tsx";

interface Props {
  edit: Editing;
  size: Shape;
  frame: RefObject<HTMLElement | null>;
  /** Hears which can't show anything, by the word of who draws them. */
  told: (cards: ReadonlySet<string>) => void;
}

/** Over the page as it lies in another shape: a frame round each card that is too small there. Nothing can be moved here. */
export function TooSmallThere({ edit, size, frame, told }: Props) {
  const { screen, page, drawn } = edit;
  const { widgets } = drawn.own;
  const desk = useMemo(
    () => ({
      node: (card: string) => {
        const root = frame.current?.querySelector(".host")?.shadowRoot;
        return root?.querySelector<HTMLElement>(`.card[data-card="${CSS.escape(card)}"]`) ?? null;
      },
    }),
    [frame],
  );
  const drawnSmall = useTooSmall(desk, () => {});
  useEffect(() => told(drawnSmall), [told, drawnSmall]);
  const items = useMemo(() => place(screen, page, size, { widgets }), [screen, page, size, widgets]);
  const small = new Set([...smallOn(screen, page, size, widgets).map(({ id }) => id), ...drawnSmall]);
  return items.map(({ card, box, isPinned }) =>
    isPinned || !small.has(card.id) ? null : (
      <div key={card.id} className={styles.small} style={styleOf(box)}>
        <span>{titleOf(card as Card, edit)}</span>
      </div>
    ),
  );
}

/** Those that are too small there, in words: by name on this page, and how many on the others. Undefined: none is. */
export function wordsOf(edit: Editing, size: Shape, drawnSmall: ReadonlySet<string>): string | undefined {
  const { screen, page, drawn } = edit;
  const on = (one: typeof page) => {
    const small = new Set(smallOn(screen, one, size, drawn.own.widgets).map(({ id }) => id));
    return one.cards.filter(({ id, off }) => !off && (small.has(id) || drawnSmall.has(id)));
  };
  const here = on(page).map((card) => titleOf(card, edit));
  const others = screen.pages.filter((one) => one.id !== page.id).reduce((sum, one) => sum + on(one).length, 0);
  if (here.length + others === 0) return undefined;
  const named = here.length > 4 ? `${here.slice(0, 3).join(", ")} and ${here.length - 3} more` : here.join(", ");
  const elsewhere = others > 0 && `${others} on other pages`;
  return `Too small there: ${[named, elsewhere].filter(Boolean).join(", and ")}`;
}
