import { Fragment, memo, type RefObject, useCallback, useMemo } from "react";
import type { Card } from "../../../formats/types.ts";
import { boxesOn } from "../../draw/boxes.ts";
import { useKeys } from "../../frame/keys.ts";
import { type Editing, nameOfAll, titleOf } from "../editing.ts";
import { roundOf, styleOf } from "../place/ghost.tsx";
import { usePlacing } from "../place/place.tsx";
import { chooseAll, copy, duplicate, hide, lock, paste, remove, unlock } from "../several/commands.ts";
import { placeOf, useCardMenu } from "../several/menu.tsx";
import type { DeskApi } from "./api.ts";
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
  return useMemo(
    () => ({ ...boxesOn({ screen, page, drawn: { own: { widgets } } }), at, node }),
    [screen, page, widgets, at, node],
  );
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

/** What of the page a key is about: the card that has the focus, or those that are chosen when that is one of them, or nothing has it. */
function aboutKeys({ picked, page }: Editing, target: HTMLElement): readonly Card[] {
  const shown = picked.filter(({ off }) => !off);
  if (target.matches("body, main")) return shown;
  // A line of the list, which has the hidden ones too.
  const listed = target.closest<HTMLElement>("[data-listed]")?.dataset.listed;
  const id = listed ?? target.dataset.card;
  const own = page.cards.filter((card) => card.id === id);
  return own.some((card) => picked.includes(card)) ? (listed ? picked : shown) : own;
}

const isAdding = (event: { ctrlKey: boolean; shiftKey: boolean }) => event.ctrlKey || event.shiftKey;

interface Props {
  edit: Editing;
  desk: DeskApi;
  /** Each press chooses one more, or one less. */
  adds: boolean;
  /** Those that a frame is pulled over now. */
  framed: readonly string[];
}

/**
 * What lies over the page: a frame for each card, to choose it by, and the label of what is chosen. The page itself can't be touched, and
 * nothing of it is drawn again for this.
 */
export const Over = memo(function Over({ edit, desk, adds, framed }: Props) {
  const { page, chosen, picked, choose, pick } = edit;
  const { frame, over } = usePlacing(edit, desk);
  const wrong = useMemo(() => wrongOn(edit), [edit]);
  const { open, menu } = useCardMenu(edit);

  useKeys((event) => {
    const target = event.target as HTMLElement;
    if (document.querySelector("[data-all-pages]")) return;
    if (event.key === "Tab" && tabbed(target, event.shiftKey)) event.preventDefault();
    if (event.key === "Escape") {
      if (picked[0] && target.closest(LABEL)) frameOf(picked[0].id)?.focus();
      choose(undefined);
    }
    // Something goes only when it is surely meant: with the focus in the panel or on another button nothing does.
    const about = aboutKeys(edit, target);
    if ((event.key === "Delete" || event.key === "Backspace") && about.length > 0) {
      event.preventDefault();
      return remove(edit, about);
    }
    if (!event.ctrlKey || event.altKey || event.shiftKey) return;
    const cards = about.length > 0 ? about : picked;
    const done = {
      a: () => {
        const [first] = chooseAll(edit);
        if (first && !target.matches("[data-card]")) frameOf(first)?.focus();
      },
      // Text that is marked is copied as anywhere.
      c: document.getSelection()?.isCollapsed === false ? undefined : () => copy(edit, cards),
      d: () => duplicate(edit, cards),
      h: () => hide(edit, target.matches("body, main") ? picked : cards),
      l: () => lock(edit, cards),
      v: () => paste(edit),
    }[event.key.toLowerCase()];
    if (!done) return;
    event.preventDefault();
    done();
  });

  const shown = picked.filter(({ id }) => desk.boxes.has(id));
  const last = shown.at(-1);
  const isLocked = shown.some(({ locked }) => locked);
  return (
    <>
      {page.cards.map((card) => {
        const { onPointerDown, onKeyDown, box = desk.boxes.get(card.id), hides } = frame?.(card) ?? {};
        if (!box) return null;
        const problem = wrong.get(card.id);
        const isChosen = picked.includes(card);
        const others = picked.filter((one) => one !== card);
        const without = others.map(({ id }) => id);
        const about = [`${titleOf(card, edit)}, ${card.at[2]} by ${card.at[3]} cells`, card.locked && ", locked"];
        const classes = [styles.card, problem && styles.wrong, framed.includes(card.id) && styles.framed];
        return (
          <Fragment key={card.id}>
            <button
              type="button"
              data-card={card.id}
              className={classes.filter(Boolean).join(" ")}
              style={{ ...styleOf(box), opacity: hides === "both" ? 0 : undefined }}
              aria-label={`${about.filter(Boolean).join("")}${problem ? `. ${problem}` : ""}`}
              aria-pressed={isChosen}
              data-tip={problem}
              onPointerDown={(event) => {
                if (event.button !== 0) return;
                const isMore = adds || isAdding(event);
                if (!isChosen) pick(isMore ? [...without, card.id] : [card.id]);
                const cards = isChosen || isMore ? [...others.filter(({ off }) => !off), card] : [card];
                onPointerDown?.(event, cards, () => {
                  // One of several can be what all of them are moved by, so it is known only now what was meant.
                  if (isChosen && isMore) pick(without);
                  else if (isChosen && others.length > 0) choose(card.id);
                });
              }}
              // Enter or Space. The pointer has chosen it when it came down.
              onClick={(event) => event.detail === 0 && choose(card.id)}
              onKeyDown={(event) => {
                if ((event.key === "Enter" || event.key === " ") && isAdding(event)) {
                  event.preventDefault();
                  pick(isChosen ? without : [...without, card.id]);
                } else if (isChosen) onKeyDown?.(event);
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                if (!isChosen) choose(card.id);
                open(placeOf(event));
              }}
            />
            {/* Right after its card, so Tab goes there next. */}
            {card === last && !hides && (
              <Label
                edit={edit}
                title={nameOfAll(shown, edit)}
                about={chosen ? `${card.at[2]} × ${card.at[3]}` : ""}
                box={roundOf(shown.map(({ id }) => desk.boxes.get(id) ?? box))}
                onCopy={() => duplicate(edit, shown)}
                onRemove={isLocked ? undefined : () => remove(edit, shown)}
                onUnlock={() => unlock(edit, shown)}
                onMore={open}
              />
            )}
          </Fragment>
        );
      })}
      {page.cards.length === 0 && <p className={styles.empty}>Nothing is on this page yet.</p>}
      {over}
      {menu}
    </>
  );
});
