import { Fragment, memo, type RefObject, useCallback, useMemo } from "react";
import { flushSync } from "react-dom";
import { type Box, place } from "../../../engine/grid/place.ts";
import type { Card, Widget } from "../../../formats/types.ts";
import { useKeys } from "../../frame/keys.ts";
import { say } from "../../frame/messages.tsx";
import { type Editing, titleOf } from "../editing.ts";
import { usePlacing } from "../place/place.tsx";
import type { DeskApi } from "./api.ts";
import { copyCard, pinnedOn, removeCard, roomFor } from "./cards.ts";
import { Label } from "./label.tsx";
import styles from "./over.module.css";

/** What the canvas knows of the page: the same function that draws it says where everything lies. */
export function useDeskApi({ screen, page, drawn }: Editing, frame: RefObject<HTMLElement | null>): DeskApi {
  const { widgets } = drawn.own;
  const at = useCallback<DeskApi["at"]>(
    ({ clientX, clientY }) => {
      const { left, top, width } = (frame.current as HTMLElement).getBoundingClientRect();
      const k = width / screen.size.width;
      return { x: (clientX - left) / k, y: (clientY - top) / k };
    },
    [frame, screen.size.width],
  );
  const node = useCallback<DeskApi["node"]>(
    (card) => {
      const root = frame.current?.querySelector(".host")?.shadowRoot;
      return root?.querySelector<HTMLElement>(`.card[data-card="${CSS.escape(card)}"]`) ?? null;
    },
    [frame],
  );
  return useMemo(() => {
    const placed = (cards: Card[]) => place(screen, { ...page, cards }, screen.size, { widgets });
    const own = placed(page.cards).filter(({ isPinned }) => !isPinned);
    return {
      boxes: new Map(own.map(({ card, box }) => [card.id, box])),
      boxOf: (cells) => placed([{ id: "", widget: "", at: cells }])[0]?.box as Box,
      pinned: pinnedOn(screen, page),
      at,
      node,
    };
  }, [screen, page, widgets, at, node]);
}

/** What the checker found wrong on each card of the page that is shown. It counts in the screen as it was sent, and here it goes by id. */
function wrongOn({ checked, page, findings }: Editing): Map<string, string> {
  const wrong = new Map<string, string>();
  for (const { level, at, problem } of findings) {
    const [, on, card] = /^pages\[(\d+)\]\.cards\[(\d+)\]/.exec(at) ?? [];
    const its = checked.pages[Number(on)];
    if (level !== "error" || its?.id !== page.id) continue;
    const { id } = its.cards[Number(card)] ?? {};
    if (id !== undefined && !wrong.has(id)) wrong.set(id, problem);
  }
  return wrong;
}

const px = (length: number) => `calc(${length}px * var(--k))`;
const styleOf = ({ left, top, width, height }: Box) => ({
  left: px(left),
  top: px(top),
  width: px(width),
  height: px(height),
});

const LABEL = "[data-label]";
const frameOf = (card: string) => document.querySelector<HTMLElement>(`button[data-card="${CSS.escape(card)}"]`);

/**
 * After the label of the chosen card comes the panel with its settings, and not the next card. Whether the focus went there, or back.
 */
function tabbed(target: HTMLElement, isBack: boolean): boolean {
  const panel = document.querySelector<HTMLElement>("aside:not([hidden])");
  const last = document.querySelector<HTMLElement>(`${LABEL} > button:last-child`);
  if (!panel || !last || target !== (isBack ? panel : last)) return false;
  (isBack ? last : panel).focus();
  return true;
}

/**
 * What lies over the page: a frame for each card, to choose it by, and the label of the one that is chosen. The page itself can't be
 * touched, and nothing of it is drawn again for this.
 */
export const Over = memo(function Over({ edit, desk }: { edit: Editing; desk: DeskApi }) {
  const { file, screen, page, chosen, choose } = edit;
  const { frame, over } = usePlacing(edit, desk);
  const wrong = useMemo(() => wrongOn(edit), [edit]);

  const copy = (card: Card) => {
    const { min } = (edit.drawn.own.widgets[card.widget] as Widget | undefined)?.size ?? {};
    const fits = (across: number, down: number) => {
      const { width, height } = desk.boxOf([0, 0, across, down]);
      return min !== undefined && width >= min.width && height >= min.height;
    };
    const at = roomFor(screen, page, [card.at[2], card.at[3]], fits);
    if (!at) return say("There is no room for a copy on this page.");
    file.change(copyCard(page.id, card.id, at));
    const made = file
      .state()
      .doc?.pages.find(({ id }) => id === page.id)
      ?.cards.at(-1);
    if (!made) return;
    flushSync(() => choose(made.id));
    // The keys go on with the new one.
    frameOf(made.id)?.focus();
  };
  const remove = (card: Card) => {
    file.change(removeCard(page.id, card.id));
    say(`${titleOf(card, edit)} removed. Ctrl+Z brings it back.`);
  };
  useKeys((event) => {
    const target = event.target as HTMLElement;
    if (event.key === "Tab" && tabbed(target, event.shiftKey)) event.preventDefault();
    if (event.key === "Escape") {
      if (chosen && target.closest(LABEL)) frameOf(chosen.id)?.focus();
      choose(undefined);
    }
    if (event.key !== "Delete" && event.key !== "Backspace") return;
    // Only the card that has the focus, or the chosen one when nothing has it: the middle gets it when what had it is gone.
    const card = target.matches("body, main") ? chosen : page.cards.find(({ id }) => id === target.dataset.card);
    if (!card) return;
    event.preventDefault();
    remove(card);
  });

  return (
    <>
      {page.cards.map((card) => {
        const { onPointerDown, onKeyDown, box = desk.boxes.get(card.id), hides } = frame?.(card) ?? {};
        if (!box) return null;
        const problem = wrong.get(card.id);
        const isChosen = card.id === chosen?.id;
        return (
          <Fragment key={card.id}>
            <button
              type="button"
              data-card={card.id}
              className={problem ? `${styles.card} ${styles.wrong}` : styles.card}
              style={{ ...styleOf(box), opacity: hides === "both" ? 0 : undefined }}
              aria-label={`${titleOf(card, edit)}, ${card.at[2]} by ${card.at[3]} cells${problem ? `. ${problem}` : ""}`}
              aria-pressed={isChosen}
              data-tip={problem}
              onPointerDown={(event) => {
                if (event.button !== 0) return;
                choose(card.id);
                onPointerDown?.(event);
              }}
              // Enter or Space. The pointer has chosen it when it came down.
              onClick={(event) => event.detail === 0 && choose(card.id)}
              onKeyDown={isChosen ? onKeyDown : undefined}
            />
            {/* Right after its card, so Tab goes there next. */}
            {isChosen && !hides && (
              <Label edit={edit} card={card} box={box} onCopy={() => copy(card)} onRemove={() => remove(card)} />
            )}
          </Fragment>
        );
      })}
      {page.cards.length === 0 && <p className={styles.empty}>Nothing is on this page yet.</p>}
      {over}
    </>
  );
});
