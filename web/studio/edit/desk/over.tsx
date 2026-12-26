import { Fragment, memo, type RefObject, useCallback, useMemo } from "react";
import type { Card } from "../../../formats/types.ts";
import { boxesOn } from "../../draw/boxes.ts";
import { useWorn } from "../../draw/worn.ts";
import { isKey, isMore } from "../../frame/keys/list.ts";
import { useKeys } from "../../frame/keys.ts";
import { stopsIn } from "../../frame/parts.ts";
import { type Editing, nameOfAll, shownOn, titleOf, wrongOn } from "../editing.ts";
import { EDGES, edgeOf, isRail, layerBoxes, layerCards, layerSpots, seen } from "../pinned/items.ts";
import { withoutPart } from "../pinned/rail/changes.ts";
import { Veil } from "../pinned/veil.tsx";
import { roundOf, styleOf } from "../place/ghost.tsx";
import { usePlacing } from "../place/place.tsx";
import { chooseAll, copy, duplicate, hide, lock, paste, remove, unlock } from "../several/commands.ts";
import { placeOf, useCardMenu } from "../several/menu.tsx";
import type { DeskApi } from "./api.ts";
import { Label } from "./label.tsx";
import styles from "./over.module.css";
import { SpotRing, spotAt, usePointed } from "./spots.tsx";

/** What the canvas knows of the page: the same function that draws it says where everything lies. */
export function useDeskApi(
  { screen, page, isLayer, picked, drawn }: Editing,
  frame: RefObject<HTMLElement | null>,
): DeskApi {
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
      return (
        root?.querySelector<HTMLElement>(
          `:is(.card[data-card="${CSS.escape(card)}"], .rail[data-rail="${CSS.escape(card)}"])`,
        ) ?? null
      );
    },
    [frame],
  );
  const chosen = isLayer ? picked : undefined;
  const whole = useWorn(page.theme ?? screen.theme, drawn).worn?.whole;
  return useMemo(() => {
    const own = chosen
      ? seen(
          screen,
          chosen.map(({ id }) => id),
        )
      : screen;
    const on = own.pages.find(({ id }) => id === page.id) ?? page;
    const all = boxesOn({ screen: own, page: on, drawn: { own: { widgets } } });
    const layer = layerBoxes(own, page.id, widgets);
    const spots = layerSpots(own, page.id, widgets, whole);
    return { ...all, ...(chosen && { boxes: layer }), layer, spots, at, node };
  }, [screen, page, chosen, widgets, whole, at, node]);
}

/** How large a card is, in words: in cells, or on which edge and how far across that. */
function sizeOf({ screen }: Editing, card: Card, isLong = false): string {
  const edge = edgeOf(card);
  const [, , across, down] = card.at;
  if (!edge) return isLong ? `${across} by ${down} cells` : `${across} × ${down}`;
  const { size } = screen.pinned?.find(({ id }) => id === card.id) ?? {};
  return `${EDGES.find(({ value }) => value === edge)?.title}, ${size} px`;
}

const LABEL = "[data-label]";
const frameOf = (card: string) => document.querySelector<HTMLElement>(`button[data-card="${CSS.escape(card)}"]`);

/**
 * After the label of the chosen card comes the panel with its settings, and after that what is left of the canvas: the next card, Add and
 * the pages. Whether the focus went there, or back.
 */
function tabbed(target: HTMLElement, isBack: boolean): boolean {
  const panel = document.querySelector<HTMLElement>("aside:not([hidden])");
  const last = document.querySelector<HTMLElement>(`${LABEL} > button:last-child`);
  const middle = last?.closest("main");
  const side = panel?.closest("[data-side]");
  if (!panel || !last || !middle || !side) return false;
  // The panel itself is no stop of its own: back from its first control comes the label.
  const inside = stopsIn(side);
  const end = inside.at(-1);
  const stops = stopsIn(middle);
  const rest = stops.slice(stops.indexOf(last) + 1);
  const to = isBack
    ? new Map<HTMLElement | undefined, HTMLElement | undefined>([
        [panel, last],
        [inside[0], last],
        [rest[0], end],
      ])
    : new Map([
        [last, panel],
        [end, rest[0]],
      ]);
  const next = to.get(target);
  // The browser goes on from the end of the panel, which would come now.
  if (!isBack && target === rest.at(-1)) end?.focus();
  next?.focus();
  return next !== undefined;
}

/** What of the page a key is about: the card that has the focus, or those that are chosen when that is one of them, or nothing has it. */
function aboutKeys({ picked, cards }: Editing, target: HTMLElement): readonly Card[] {
  const shown = picked.filter(({ off }) => !off);
  if (target.matches("body, main")) return shown;
  // A line of the list, which has the hidden ones too.
  const listed = target.closest<HTMLElement>("[data-listed]")?.dataset.listed;
  const id = listed ?? target.dataset.card;
  const own = cards.filter((card) => card.id === id);
  return own.some((card) => picked.includes(card)) ? (listed ? picked : shown) : own;
}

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
  const { page, isLayer, cards: all, chosen, picked, choose, pick, part, toPart } = edit;
  const { frame, over } = usePlacing(edit, desk);
  const wrong = useMemo(
    // The first that is said of each.
    () =>
      new Map(
        wrongOn(edit)
          .map(({ id, problem }) => [id, problem] as const)
          .toReversed(),
      ),
    [edit],
  );
  const { open, menu } = useCardMenu(edit);
  const { pointed, over: pointedOn } = usePointed(desk);

  useKeys((event) => {
    const target = event.target as HTMLElement;
    if (document.querySelector("[data-all-pages]")) return;
    // Whoever chooses several goes from one to the next.
    if (isKey(event, "round") && chosen && !adds && tabbed(target, event.shiftKey)) event.preventDefault();
    if (isKey(event, "unchoose")) {
      if (picked[0] && target.closest(`${LABEL}, aside`)) frameOf(picked[0].id)?.focus();
      choose(undefined);
    }
    // Something goes only when it is surely meant: with the focus in the panel or on another button nothing does.
    const about = aboutKeys(edit, target);
    if (isKey(event, "remove") && about.length > 0) {
      event.preventDefault();
      // One key of the rail is chosen, so it is about that one, and not about the rail.
      if (chosen && part && about.length === 1 && about[0] === chosen && isRail(chosen)) {
        edit.file.change(withoutPart(chosen.id, part));
        return toPart(chosen.id);
      }
      return remove(edit, about);
    }
    const cards = about.length > 0 ? about : picked;
    const all = () => {
      const [first] = chooseAll(edit);
      if (first && !target.matches("[data-card]")) frameOf(first)?.focus();
    };
    // Text that is marked is copied as anywhere.
    const copies = document.getSelection()?.isCollapsed === false ? undefined : () => copy(edit, cards);
    const does = [
      ["selectAll", all],
      ["copy", copies],
      ["duplicate", () => duplicate(edit, cards)],
      ["hide", () => hide(edit, target.matches("body, main") ? picked : cards)],
      ["lock", () => lock(edit, cards)],
      ["paste", () => paste(edit)],
    ] as const;
    const done = does.find(([id]) => isKey(event, id))?.[1];
    if (!done) return;
    event.preventDefault();
    done();
  });

  const shown = picked.filter(({ id }) => desk.boxes.has(id));
  const last = shown.at(-1);
  const isLocked = shown.some(({ locked }) => locked);
  return (
    <>
      {isLayer && <Veil size={edit.screen.size} boxes={desk.boxes} />}
      {!isLayer && <Pinned edit={edit} desk={desk} pointedOn={pointedOn} />}
      {all.map((card) => {
        const { onPointerDown, onKeyDown, box = desk.boxes.get(card.id), hides } = frame?.(card) ?? {};
        if (!box) return null;
        const problem = wrong.get(card.id);
        const isChosen = picked.includes(card);
        const others = picked.filter((one) => one !== card);
        const without = others.map(({ id }) => id);
        const about = [`${titleOf(card, edit)}, ${sizeOf(edit, card, true)}`, card.locked && ", locked"];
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
              {...(isRail(card) && pointedOn(card.id))}
              onPointerDown={(event) => {
                if (event.button !== 0) return;
                const isAdded = adds || isMore(event);
                if (!isChosen) pick(isAdded ? [...without, card.id] : [card.id]);
                const cards = isChosen || isAdded ? [...others.filter(({ off }) => !off), card] : [card];
                const spot = isRail(card) && !isAdded ? spotAt(desk, card.id, event) : undefined;
                onPointerDown?.(event, cards, () => {
                  if (isRail(card) && !isAdded) return toPart(card.id, spot);
                  // One of several can be what all of them are moved by, so it is known only now what was meant.
                  if (isChosen && isAdded) pick(without);
                  else if (isChosen && others.length > 0) choose(card.id);
                });
              }}
              // Enter or Space. The pointer has chosen it when it came down.
              onClick={(event) => {
                if (event.detail !== 0) return;
                if (adds) pick(isChosen ? without : [...without, card.id]);
                else choose(card.id);
              }}
              onKeyDown={(event) => {
                if (isKey(event, "more")) {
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
                about={chosen ? sizeOf(edit, card) : ""}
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
      {!isLayer && <Pinned isOver edit={edit} desk={desk} pointedOn={pointedOn} />}
      {pointed && !(pointed.rail === chosen?.id && pointed.id === part) && (
        <SpotRing key="pointed" desk={desk} {...pointed} isChosen={false} />
      )}
      {chosen && part && isRail(chosen) && <SpotRing key="part" desk={desk} rail={chosen.id} id={part} isChosen />}
      {shownOn(edit, all).length === 0 && (isLayer || page.cards.length === 0) && (
        <p className={styles.empty}>
          {isLayer ? "Nothing is pinned here yet. Press Add." : "Nothing is on this page yet."}
        </p>
      )}
      {over}
      {menu}
    </>
  );
});

/** While the page is changed, what is pinned over it is pressed to go there: the rail to the key that was meant. A widget that
 * floats is under the frames of the page's cards, which could not be reached otherwise. A rail is `isOver` them. */
function Pinned(props: {
  edit: Editing;
  desk: DeskApi;
  isOver?: boolean;
  pointedOn: ReturnType<typeof usePointed>["over"];
}) {
  const { edit, desk, isOver = false, pointedOn } = props;
  return layerCards(edit.screen).map((card) => {
    if (isRail(card) !== isOver) return null;
    const box = desk.layer.get(card.id);
    if (!box) return null;
    const title = titleOf(card, edit);
    const go = (event: { clientX: number; clientY: number }) =>
      edit.toPart(card.id, isRail(card) ? spotAt(desk, card.id, event) : undefined);
    return (
      <button
        key={card.id}
        type="button"
        data-pinned-card={card.id}
        className={styles.card}
        style={styleOf(box)}
        aria-label={`${title}, on every page. Change it`}
        data-tip={`${title}, on every page. Press to change it`}
        {...(isRail(card) && pointedOn(card.id))}
        onClick={go}
        onContextMenu={(event) => {
          event.preventDefault();
          go(event);
        }}
      />
    );
  });
}
