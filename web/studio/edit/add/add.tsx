import { type PointerEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import type { Change } from "../../files/document.ts";
import { say } from "../../frame/messages.tsx";
import type { DeskApi } from "../desk/api.ts";
import { roomFor } from "../desk/cards.ts";
import type { Editing } from "../editing.ts";
import { addPage, MOST_PAGES } from "../pages/changes.ts";
import { addCard } from "../place/changes.ts";
import { focusCard } from "../place/drag.ts";
import { follow } from "../place/follow.ts";
import { cellAt, groundOf, hasLeast, isOnScreen, usualSize } from "../place/ground.ts";
import { drop, type Lands } from "../place/rules.ts";
import { show, shownOf } from "../place/shown.ts";
import styles from "./add.module.css";
import { type Found, Shelf } from "./shelf.tsx";

/** Adding to the page: a list of all widgets. A click puts one where there is room, and it can be dragged to where it should be. */
export function Add({ edit, desk }: { edit: Editing; desk: DeskApi }): ReactNode {
  const now = useRef({ edit, desk });
  now.current = { edit, desk };
  const [by, setBy] = useState<Element>();
  /** Whether it was open when the button was pressed: the press has closed it by then. */
  const wasOpen = useRef(false);
  /** The one there is no room for. */
  const [full, setFull] = useState<Found>();
  const [carried, setCarried] = useState<string>();
  const tag = useRef<HTMLParagraphElement>(null);
  /** The new card, until the keys go on with it. */
  const made = useRef<string>(undefined);
  const { screen, page, chosen } = edit;
  useEffect(() => {
    if (chosen === undefined || chosen.id !== made.current) return;
    made.current = undefined;
    focusCard(chosen.id);
  }, [chosen]);

  const close = () => {
    setBy(undefined);
    setFull(undefined);
  };
  /** Does it, and goes on with the card that came: the last one of its page. */
  const put = (change: Change<Screen>, of?: (doc: Screen) => Screen["pages"][0] | undefined) => {
    const { file, page, choose, show } = now.current.edit;
    const before = file.state().doc;
    file.change(change);
    const after = file.state().doc;
    const on = after && (of ? of(after) : after.pages.find(({ id }) => id === page.id));
    const card = on?.cards.at(-1);
    if (after === before || !on || !card) return;
    // The focus goes back to the button first.
    flushSync(close);
    made.current = card.id;
    if (on.id !== page.id) show(on.id);
    choose(card.id);
  };

  /** Where it would lie on this page, in its usual size or else the largest there is room for. */
  const roomOn = (doc: Screen, on: Screen["pages"][0], { name }: Found) =>
    roomFor(doc, on, usualSize(edit, desk, name), (w, h) => hasLeast(edit, desk, name, [0, 0, w, h]));
  const add = (widget: Found) => {
    const at = roomOn(screen, page, widget);
    if (at) put(addCard(page.id, { widget: widget.name, at }));
    else setFull(widget);
  };
  const withPage = full && screen.pages.length < MOST_PAGES ? addPage(screen) : undefined;
  const newPage = withPage?.pages.at(-1);
  const onNew = withPage && newPage && full && roomOn(withPage, newPage, full);
  const addWithPage = (widget: string, at: NonNullable<typeof onNew>) =>
    put(
      (doc) => {
        const next = addPage(doc);
        const id = next?.pages.at(-1)?.id;
        return next && id ? addCard(id, { widget, at })(next) : undefined;
      },
      (doc) => doc.pages.at(-1),
    );

  const drag = ({ name, title }: Found, event: PointerEvent) => {
    // A finger moves the list.
    if (event.button !== 0 || event.pointerType === "touch") return;
    let lands: Lands | undefined;
    follow(event.nativeEvent, {
      cursor: "grabbing",
      onBegin: () =>
        flushSync(() => {
          // It would lie over the page.
          close();
          setCarried(title);
        }),
      onMove(event) {
        const { edit, desk } = now.current;
        const to = desk.at(event);
        const size = usualSize(edit, desk, name);
        lands = isOnScreen(edit, to) ? drop(groundOf(edit, desk, name), cellAt(edit, desk, to), { size }) : undefined;
        show(lands && shownOf(edit, lands, size, title));
        if (!tag.current) return;
        tag.current.style.translate = `${event.clientX + 14}px ${event.clientY + 12}px`;
        // Over the page it is said there.
        tag.current.style.visibility = lands ? "hidden" : "";
      },
      onEnd(isDone) {
        show(undefined);
        setCarried(undefined);
        if (!isDone || !lands) return;
        if (lands.kind === "no") return say(`${lands.why}.`);
        const { at, others } = lands;
        const instead = lands.kind === "replace" ? lands.on : undefined;
        put(addCard(now.current.edit.page.id, { widget: name, at, others, instead }));
      },
    });
  };

  return (
    <>
      <Button
        kind="bare"
        icon="plus"
        aria-haspopup="dialog"
        aria-expanded={by !== undefined}
        onPointerDown={() => {
          wasOpen.current = by !== undefined;
        }}
        onClick={(event) => {
          if (!wasOpen.current) setBy(event.currentTarget);
          wasOpen.current = false;
        }}
      >
        Add
      </Button>
      {by && (
        <Shelf by={by} widgets={edit.around.widgets} onChoose={add} onDrag={drag} onClose={close}>
          {full && (
            <>
              <p>
                {onNew || !withPage
                  ? `There is no room for ${full.title} on this page.`
                  : `${full.title} needs more room than a page of this screen has.`}
              </p>
              {onNew && <Button onClick={() => addWithPage(full.name, onNew)}>Put it on a new page</Button>}
            </>
          )}
        </Shelf>
      )}
      {carried && (
        <p ref={tag} className={styles.carried}>
          {carried}
        </p>
      )}
    </>
  );
}
