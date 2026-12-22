import { useMemo, useState } from "react";
import type { Page, Screen } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { boxesOn } from "../draw/boxes.ts";
import type { OwnScreen } from "../draw/own.ts";
import { roomOn } from "../draw/room.ts";
import { Small } from "../draw/small.tsx";
import { MINE } from "../files/whole.ts";
import { go } from "../frame/address.ts";
import { bring, type Thing } from "../pick/widget/thing.ts";
import styles from "./widgets.module.css";

/** As many pages as a screen can have. */
const MOST_PAGES = 60;
const NEW: Page = { id: "", title: "A new page", cards: [] };

interface Props {
  thing: Thing;
  around: Around;
  /** Those that can be opened. */
  screens: readonly OwnScreen[];
  /** The one that is chosen at first. */
  first: string | undefined;
  onClose: () => void;
}

/** Asks for the screen and the page. Edit opens there, and puts it where there is room. */
export function PutQuestion({ thing, around, screens, first, onClose }: Props) {
  const [chosen, choose] = useState(first ?? screens[0]?.id ?? "");
  const screen = around.screens.get(MINE + chosen)?.doc;
  const pages = useMemo(() => {
    if (!screen) return [];
    const all = screen.pages.length < MOST_PAGES ? [...screen.pages, NEW] : screen.pages;
    return all.map((page) => ({ page, hasRoom: hasRoomOn(screen, page, thing.widget, around) }));
  }, [screen, thing.widget, around]);
  const put = (page: Page) => {
    bring({ screen: chosen, page: page.id || undefined, thing });
    onClose();
    if (page.id) go("edit", chosen, page.id);
    else go("edit", chosen);
  };
  return (
    <Dialog title={`Put ${thing.title} on a page`} onClose={onClose} foot={<Button onClick={onClose}>Cancel</Button>}>
      {screens.length === 0 ? (
        <>
          <p>You have no screen yet. Make one first, and then put it there.</p>
          <Buttons>
            <Button onClick={() => go("screens")}>Go to Screens</Button>
          </Buttons>
        </>
      ) : (
        <>
          <Field label="Screen">
            <Choice
              value={chosen}
              options={screens.map(({ id, title }) => ({ value: id, title }))}
              onChange={({ target }) => choose(target.value)}
            />
          </Field>
          {screen && pages.every(({ hasRoom }) => !hasRoom) && (
            <Note kind="alert">
              <p>{`${thing.title} needs more room than a page of this screen has.`}</p>
            </Note>
          )}
          <ul className={styles.pages} aria-label="Pages">
            {screen &&
              pages.map(({ page, hasRoom }) => (
                <li key={page.id}>
                  <button type="button" disabled={!hasRoom} onClick={() => put(page)}>
                    {page.id ? (
                      <Small name={MINE + chosen} screen={screen} page={page.id} />
                    ) : (
                      <i aria-hidden="true">+</i>
                    )}
                    <b>{page.title}</b>
                    {!hasRoom && <small>No room</small>}
                  </button>
                </li>
              ))}
          </ul>
        </>
      )}
    </Dialog>
  );
}

const hasRoomOn = (screen: Screen, page: Page, widget: string, around: Around) =>
  roomOn({ screen, around }, boxesOn({ screen, page, drawn: { own: { widgets: {} } } }), page, widget) !== undefined;
