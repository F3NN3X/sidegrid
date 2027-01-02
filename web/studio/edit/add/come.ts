import { useEffect, useRef, useState } from "react";
import { boxesOn } from "../../draw/boxes.ts";
import { roomOn } from "../../draw/room.ts";
import { say } from "../../frame/messages.tsx";
import { brought } from "../../pick/widget/thing.ts";
import type { Editing } from "../editing.ts";
import { addPage } from "../pages/changes.ts";
import { addCard } from "../place/changes.ts";
import { focusCard } from "../place/drag.ts";
import { onNewPage } from "../several/changes.ts";

/** Puts the widget on the page that another section opened Edit for. Somebody can have changed the page since it was said that it has room. `isDrawn`: the cards are there. */
export function useComing(id: string, edit: Editing | undefined, isDrawn: boolean) {
  const [coming, setComing] = useState(() => brought(id));
  /** The new card, until the keys go on with it. */
  const made = useRef<string>(undefined);
  useEffect(() => {
    if (!coming || !edit) return;
    setComing(undefined);
    const { page: on, thing } = coming;
    const { file, screen } = edit;
    const whole = on === undefined ? addPage(screen) : screen;
    const page = on === undefined ? whole?.pages.at(-1) : screen.pages.find((one) => one.id === on);
    const asks = whole && { screen: whole, around: edit.around, drawn: edit.drawn };
    const at = asks && page && roomOn(asks, boxesOn({ ...asks, page, drawn: edit.drawn }), page, thing.widget);
    if (!page || !at) return say(`No room for ${thing.title}. Free space or add a page.`);
    const added = (to: string) => addCard(to, { ...thing, at });
    file.change(on === undefined ? onNewPage(added) : added(page.id));
    const now = file.state().doc?.pages.find((one) => one.id === page.id);
    const card = now?.cards.at(-1);
    if (!card || now === page) return say(`Couldn't add ${thing.title}. Try another page.`);
    say(`Added ${thing.title} to ${page.title}. Press Ctrl+Z to undo.`);
    if (page.id !== edit.page.id) edit.show(page.id);
    made.current = card.id;
    edit.choose(card.id);
  }, [coming, edit]);
  const chosen = edit?.chosen?.id;
  // It is drawn now: a new page isn't shown at once.
  useEffect(() => {
    if (!isDrawn || chosen === undefined || chosen !== made.current) return;
    made.current = undefined;
    focusCard(chosen);
  }, [chosen, isDrawn]);
}
