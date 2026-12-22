import { useEffect, useRef, useState } from "react";
import { boxesOn } from "../../draw/boxes.ts";
import { roomOn } from "../../draw/room.ts";
import { say } from "../../frame/messages.tsx";
import { brought } from "../../pick/widget/thing.ts";
import type { Editing } from "../editing.ts";
import { addPage } from "../pages/changes.ts";
import { addCard, onNewPage } from "../place/changes.ts";
import { focusCard } from "../place/drag.ts";

/** Puts the widget on the page that another section opened Edit for. Somebody can have changed the page since it was said that it has room. */
export function useComing(id: string, edit: Editing | undefined) {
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
    if (!page || !at) return say(`There is no room for ${thing.title} on this page any more.`);
    file.change(on === undefined ? onNewPage({ ...thing, at }) : addCard(page.id, { ...thing, at }));
    const now = file.state().doc?.pages.find((one) => one.id === page.id);
    const card = now?.cards.at(-1);
    if (!card || now === page) return say(`${thing.title} couldn't be put on this page.`);
    say(`${thing.title} is on ${page.title}. Ctrl+Z takes it back.`);
    if (page.id !== edit.page.id) edit.show(page.id);
    made.current = card.id;
    edit.choose(card.id);
  }, [coming, edit]);
  const chosen = edit?.chosen?.id;
  // It is drawn now: a new page isn't shown at once.
  useEffect(() => {
    if (chosen === undefined || chosen !== made.current) return;
    made.current = undefined;
    focusCard(chosen);
  }, [chosen]);
}
