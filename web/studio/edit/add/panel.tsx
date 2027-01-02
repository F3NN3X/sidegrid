import { type PointerEvent, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Card, Page, Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { wornOn } from "../../draw/one.ts";
import { roomOn, usualSize } from "../../draw/room.ts";
import type { Change } from "../../files/document.ts";
import { Edge } from "../../frame/edge.tsx";
import { follow } from "../../frame/follow.ts";
import { keysOf } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import pointer from "../../pick/value/carried.module.css";
import { type Found, find } from "../../pick/value/found.ts";
import { Hidden } from "../../pick/value/hidden.tsx";
import { ValueList } from "../../pick/value/list.tsx";
import { useNameOf, useValues } from "../../pick/value/now.ts";
import { Others } from "../../pick/value/others.tsx";
import { search, widgetsOf } from "../../pick/widget/kinds.ts";
import { Shelf } from "../../pick/widget/shelf.tsx";
import { ofWidget } from "../../pick/widget/thing.ts";
import type { DeskApi } from "../desk/api.ts";
import { type Editing, titleOf } from "../editing.ts";
import { addPage, MOST_PAGES } from "../pages/changes.ts";
import { addItems, placeItems, type Where } from "../pinned/changes.ts";
import { itemOf, ON, onThe, pinNew } from "../pinned/commands.ts";
import { nearest, shownAfter } from "../pinned/edges.ts";
import { Ready } from "../pinned/ready.tsx";
import { addCard } from "../place/changes.ts";
import { focusCard } from "../place/drag.ts";
import { cellAt, groundOf, isOnScreen } from "../place/ground.ts";
import { drop, type Lands } from "../place/rules.ts";
import { show, shownOf } from "../place/shown.ts";
import { onNewPage } from "../several/changes.ts";
import { canBeOn, intoCard, ofValue, putInto, type Thing } from "./adding.ts";
import styles from "./panel.module.css";
import { CANVAS, focusSearch, type Picker, thePicker } from "./picker.ts";
import { takesAny } from "./takes.ts";

type Tab = "widgets" | "values";
/** The one that was open last, as long as the window is there. */
let last: Tab = "widgets";

/** What comes, as long as it is dragged. No id is like this. */
const NEW = "-";
/** So near an edge, as a part of the way across, something is pinned to that and not in place. */
const NEAR = 0.2;

/** What the keys go on with once a card is there: its presets when it was made for a value, and else the card itself. */
const PRESETS = 'aside [role="radiogroup"][aria-label="Presets"] [tabindex="0"]';

interface Props {
  edit: Editing;
  desk: DeskApi;
  picker: Picker;
  /** It is pinned, and the screen has made room for it. Otherwise it goes when the canvas is pressed. */
  isBeside: boolean;
  /** The screen lies beside it for as long as it is open. */
  hasMoved: boolean;
  /** Where it begins when it lies over the screen: under the pages, and what is told of them, so one can go to another with it open. */
  top?: number;
  /** The canvas is about to be pressed, and that closes it. */
  onLeave: () => void;
  /** A card came that somebody wants to see. */
  onAdded: (card: string) => void;
}

/**
 * Closes it with Escape or a press on the canvas, and with nothing else: what is added next can be for a page that the user goes to first.
 * When it is beside the screen, only Escape in it does. `isBusy`: that is about the drag now.
 */
function useLeave(
  { close }: Picker,
  onLeave: () => void,
  { isBeside, isBusy }: Record<"isBeside" | "isBusy", boolean>,
) {
  useEffect(() => {
    if (isBusy) return;
    const isIn = (event: Event) => thePicker()?.contains(event.target as Node) === true;
    const pressed = (event: Event) => {
      if (isBeside || !(event.target as Element).closest?.(`[${CANVAS}]`)) return;
      onLeave();
      close();
    };
    // Before anybody else on the canvas: Escape closes the top thing only.
    const typed = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || (isBeside && !isIn(event))) return;
      if (document.querySelector('dialog[open], [popover="auto"]:popover-open, [data-all-pages]')) return;
      event.preventDefault();
      event.stopPropagation();
      close();
    };
    window.addEventListener("pointerdown", pressed, true);
    window.addEventListener("keydown", typed, true);
    return () => {
      window.removeEventListener("pointerdown", pressed, true);
      window.removeEventListener("keydown", typed, true);
    };
  }, [close, onLeave, isBeside, isBusy]);
}

/** Widgets and values, to be put on the page: a press puts one where there is room, and it can be dragged to where it should be. */
export function PickerPanel({ edit, desk, picker, isBeside, hasMoved, top, onLeave, onAdded }: Props) {
  const now = useRef({ edit, desk });
  now.current = { edit, desk };
  const { side, isPinned, close, pin } = picker;
  const [tab, setTab] = useState(last);
  const [asked, ask] = useState("");
  /** The one there is no room for. */
  const [full, setFull] = useState<Thing>();
  const [carried, setCarried] = useState<string>();
  /** The card that a value goes into when it is pressed, and not dragged. */
  const [into, setInto] = useState<string>();
  const tag = useRef<HTMLParagraphElement>(null);
  /** The new card, until the keys go on with it. */
  const made = useRef<{ card: string; isPressed: boolean; isValue: boolean }>(undefined);
  const { around, screen, page, isLayer, chosen } = edit;
  const nameOf = useNameOf();
  const widgets = useMemo(() => widgetsOf(around), [around]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only what the cards wear of these two, so nothing is drawn again for a card.
  const worn = useMemo(() => wornOn({ screen, page }), [page.theme, screen.theme, screen.cards, screen.font]);
  const all = useValues();
  const values = useMemo(() => all.filter((value) => canBeOn({ around }, value)), [all, around]);
  const found = useMemo(() => find(values, asked), [values, asked]);
  const count = useMemo(() => (asked ? search(widgets, asked).length : undefined), [widgets, asked]);
  useLeave(picker, onLeave, { isBeside, isBusy: carried !== undefined });

  // biome-ignore lint/correctness/useExhaustiveDependencies: what was said is of that page, so it goes with it.
  useEffect(() => setFull(undefined), [edit.id, page.id]);

  /** Goes on with a card, on whatever page it is. */
  const goOn = (card: string, on: Page, { isPressed, isValue = false }: { isPressed: boolean; isValue?: boolean }) => {
    const { edit } = now.current;
    made.current = { card, isPressed, isValue };
    if (on.id !== edit.page.id) edit.show(on.id);
    flushSync(() => edit.choose(card));
  };
  useEffect(() => {
    if (chosen === undefined || chosen.id !== made.current?.card) return;
    const { isPressed, isValue } = made.current;
    const presets = isPressed && isValue && document.querySelector<HTMLElement>(PRESETS);
    made.current = undefined;
    if (presets) presets.focus({ preventScroll: true });
    else focusCard(chosen.id);
    // Nobody chose where it lies, so that is to be seen. After a drag the picker comes back.
    if (isPressed && !isBeside) close();
    onAdded(chosen.id);
  }, [chosen, isBeside, close, onAdded]);

  /** Does it, and goes on with the card that came: the last one of its page. */
  const put = (change: Change<Screen>, thing: Thing, isPressed: boolean, of?: (doc: Screen) => Page | undefined) => {
    const { file, page } = now.current.edit;
    const before = file.state().doc;
    file.change(change);
    const after = file.state().doc;
    const on = after && (of ? of(after) : after.pages.find(({ id }) => id === page.id));
    const card = on?.cards.at(-1);
    if (after === before || !on || !card) return;
    setFull(undefined);
    if (thing.value && now.current.edit.around.widgets.get(thing.widget)?.doc?.presets)
      say(`Added ${thing.title}. Adjust its appearance on the right.`);
    goOn(card.id, on, { isPressed, isValue: thing.value !== undefined });
  };
  const putIn = (card: Card, value: Found, isPressed: boolean) => {
    const { edit } = now.current;
    const does = intoCard(edit, card, value, nameOf);
    if (!does) return say(`${titleOf(card, edit)} can't show this.`);
    if ("why" in does) return say(`${does.why}.`);
    edit.file.change(putInto(edit, card.id, value));
    say(`${does.does}.`);
    goOn(card.id, edit.page, { isPressed });
  };

  /** Pins it, and goes on with it. */
  const pinIt = (thing: Thing, where: Where, isPressed: boolean, more?: Parameters<typeof pinNew>[2]) => {
    const { edit } = now.current;
    const card = pinNew(edit, itemOf(thing, where), more);
    if (card === undefined) return;
    if (isPressed && !isBeside) close();
    onAdded(card);
  };
  const add = (thing: Thing) => {
    if (isLayer) return pinIt(thing, onThe(edit, "bottom", thing.widget), true);
    const at = roomOn(edit, desk, page, thing.widget);
    if (at) put(addCard(page.id, { ...thing, at }), thing, true);
    else setFull(thing);
  };
  const withPage = full && screen.pages.length < MOST_PAGES ? addPage(screen) : undefined;
  const newPage = withPage?.pages.at(-1);
  const onNew = withPage && newPage && full && roomOn({ ...edit, screen: withPage }, desk, newPage, full.widget);
  const addWithPage = (thing: Thing, at: NonNullable<typeof onNew>) =>
    put(
      onNewPage((to) => addCard(to, { ...thing, at })),
      thing,
      true,
      (doc) => doc.pages.at(-1),
    );

  const drag = (thing: Thing, event: PointerEvent) => {
    if (event.button !== 0) return;
    const { widget, title, value } = thing;
    const cardOf = (id: string) => now.current.edit.cards.find((card) => card.id === id);
    let lands: Lands | undefined;
    /** What is pinned can go to an edge. */
    let edge: Where | undefined;
    follow(event.nativeEvent, {
      cursor: "grabbing",
      onBegin: () =>
        flushSync(() => {
          setFull(undefined);
          setCarried(title);
        }),
      onMove(event) {
        const { edit, desk } = now.current;
        const to = desk.at(event);
        const size = usualSize(edit, desk, widget);
        const into = (id: string) => {
          const card = value && cardOf(id);
          return card && intoCard(edit, card, value, nameOf);
        };
        // Beside the screen it lies over the end of a page that is zoomed.
        const isOver = isOnScreen(edit, to) && !((isBeside || hasMoved) && thePicker()?.contains(under(event)));
        const near = isLayer && isOver ? nearest(edit.screen, to) : undefined;
        edge = near && near.far < NEAR ? onThe(edit, near.edge, widget) : undefined;
        if (near && edge) {
          const item = { ...itemOf(thing, edge), id: NEW };
          show(shownAfter(edit, addItems([item]), NEW, () => `${title} ${ON[near.edge]}`));
        }
        lands =
          isOver && !edge ? drop(groundOf(edit, desk, widget), cellAt(edit, desk, to), { size, into }) : undefined;
        if (!edge) show(lands && shownOf(edit, lands, size, title));
        if (!tag.current) return;
        tag.current.style.translate = `${event.clientX + 14}px ${event.clientY + 12}px`;
        // Over the page it is said there.
        tag.current.style.visibility = lands || edge ? "hidden" : "";
      },
      onEnd(isDone) {
        show(undefined);
        flushSync(() => setCarried(undefined));
        if (isDone && edge) return pinIt(thing, edge, false);
        if (!isDone || !lands) return;
        if (lands.kind === "no") return say(`${lands.why}.`);
        const on = lands.kind === "into" ? cardOf(lands.on) : undefined;
        if (on && value) return putIn(on, value, false);
        const { at, others } = lands;
        const instead = lands.kind === "replace" ? lands.on : undefined;
        if (isLayer)
          return pinIt(thing, { at }, false, { instead, before: others.length > 0 ? placeItems(others) : undefined });
        put(addCard(now.current.edit.page.id, { ...thing, at, others, instead }), thing, false);
      },
    });
  };

  const turn = (next: Tab) => {
    last = next;
    setTab(next);
  };
  /** Nothing here is about what is looked for, but something in the other tab is. */
  const elsewhere = (to: Tab, one: string, many: number) =>
    many > 0 && (
      <Button
        onClick={() => {
          flushSync(() => turn(to));
          focusSearch();
        }}
      >
        {many === 1 ? `1 ${one} has it. Show it` : `${many} ${one}s have it. Show them`}
      </Button>
    );
  const takesOne = chosen && takesAny(around.widgets.get(chosen.widget)?.doc) ? chosen : undefined;
  const goesInto = takesOne && into === takesOne.id ? takesOne : undefined;
  const isAway = carried !== undefined && !isBeside;
  const counted = (title: string, count: number | undefined) => (count === undefined ? title : `${title} ${count}`);
  return (
    <>
      <section
        data-picker
        data-part-of-window
        data-side
        aria-label={isLayer ? "Pin to every page" : "Add to the page"}
        className={isAway ? `${styles.panel} ${styles.away}` : styles.panel}
        style={{ width: side.width, top }}
      >
        <div className={styles.box}>
          <header>
            <h2>{isLayer ? "Pin" : "Add"}</h2>
            <Button
              kind="bare"
              icon="pin"
              tip={isPinned ? "Float over screen" : "Dock beside screen"}
              aria-pressed={isPinned}
              onClick={() => pin(!isPinned)}
            />
            <Button kind="bare" icon="close" tip={`Close (${keysOf("close")})`} onClick={close} />
          </header>
          <Segments
            label="Add to page"
            options={[
              { value: "widgets", title: counted("Widgets", count) },
              { value: "values", title: counted("Values", asked ? found.length : undefined) },
            ]}
            value={tab}
            onValue={turn}
          />
          {full && (
            <Note kind="alert">
              <p>
                {onNew || !withPage
                  ? `There is no room for ${full.title} on this page. Drag it onto a card to put it there.`
                  : `${full.title} is too large for this screen. Resize the screen first.`}
              </p>
              {onNew && <Button onClick={() => addWithPage(full, onNew)}>Add to new page</Button>}
            </Note>
          )}
          {tab === "values" && takesOne && (
            <Segments
              label="Value destination"
              options={[
                { value: "page", title: isLayer ? "Pinned" : "On the page" },
                { value: "card", title: `Into ${titleOf(takesOne, edit)}` },
              ]}
              value={goesInto ? "card" : "page"}
              onValue={(to) => setInto(to === "card" ? takesOne.id : undefined)}
            />
          )}
          {isLayer && tab === "widgets" && !asked && (
            <Ready
              edit={edit}
              onPinned={(card) => {
                if (!isBeside) close();
                onAdded(card);
              }}
            />
          )}
          {tab === "widgets" ? (
            <Shelf
              {...{ around, worn, widgets, asked }}
              name={`mine/${edit.id}`}
              onAsk={ask}
              none={
                <div className={styles.nothing}>
                  <p>No matching widgets.</p>
                  {elsewhere("values", "value", found.length)}
                </div>
              }
              onChoose={(one) => add(ofWidget(around, one))}
              onDrag={(one, event) => drag(ofWidget(around, one), event)}
            />
          ) : (
            <>
              <ValueList
                {...{ found, asked }}
                onAsk={ask}
                empty={elsewhere("widgets", "widget", count ?? 0)}
                onChoose={(value) => value && (goesInto ? putIn(goesInto, value, true) : add(ofValue(edit, value)))}
                onDrag={(value, event) => drag(ofValue(now.current.edit, value), event)}
              />
              <Others />
              <Hidden />
            </>
          )}
        </div>
        <Edge
          side={{ ...side, open: true, setOpen: (isOpen) => !isOpen && close() }}
          at="left"
          label="Width of the picker"
          hasClose
        />
      </section>
      {carried !== undefined && (
        <p ref={tag} className={pointer.carried}>
          {carried}
        </p>
      )}
    </>
  );
}

const under = ({ clientX, clientY }: { clientX: number; clientY: number }) =>
  document.elementFromPoint(clientX, clientY);

/** The button that opens the picker, and closes it. */
export function AddButton({ picker: { isOpen, open, close } }: { picker: Picker }) {
  return (
    <Button
      data-adds
      kind="main"
      icon="plus"
      tip={`Add widgets and values (${keysOf("add")})`}
      aria-expanded={isOpen}
      onClick={() => {
        if (isOpen) return close();
        flushSync(open);
        focusSearch();
      }}
    >
      Add
    </Button>
  );
}
