import { useEffect, useMemo, useState } from "react";
import type { Card, Screen, Widget, WireChecked } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { oneCard } from "../draw/one.ts";
import { sizesOf } from "../draw/sizes.ts";
import { type Place, placesOfWidget } from "../draw/used.ts";
import { whoseIs } from "../draw/whose.ts";
import { useMistake } from "../draw/worn.ts";
import { isEditor, isHeld, NO_CHANGE } from "../editor.ts";
import { idOf } from "../files/own.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { Name } from "../form/name.tsx";
import { Pictures } from "../form/pictures.tsx";
import { wear } from "../form/settings.ts";
import { go } from "../frame/address.ts";
import { inApp, openWidget } from "../frame/app.ts";
import { originOf, type Shown } from "../pick/widget/kinds.ts";
import { connectionFor, type Thing } from "../pick/widget/thing.ts";
import { send } from "../server.ts";
import { Closely } from "./closely.tsx";
import { Shows } from "./shows.tsx";
import styles from "./widgets.module.css";

const STANDARD = "";

/** What can be done with one of the user's own, also when it is broken. */
function OwnButtons({ name, onDelete }: { name: string; onDelete: () => void }) {
  return (
    <>
      {inApp && <Button onClick={() => void openWidget(idOf(name))}>Open its folder</Button>}
      <Button icon="trash" onClick={onDelete}>
        Delete
      </Button>
    </>
  );
}

/** What the checker finds wrong in one of the user's own, which can be written by hand. Undefined: nothing, or nobody can say. */
function useWrong(name: string, doc: Widget): string | undefined {
  const [wrong, setWrong] = useState<string>();
  useEffect(() => {
    if (originOf(name) !== "mine") return;
    let isOver = false;
    const check = async () => {
      const answer = await send("POST", `/api/check/widgets/${encodeURIComponent(idOf(name))}`, doc);
      const { findings } = (await answer.json()) as Partial<WireChecked>;
      const found = findings?.find(({ level }) => level === "error");
      if (!isOver) setWrong(found && `${found.problem}${found.at && ` (${found.at})`}.`);
    };
    check().catch(() => {});
    return () => {
      isOver = true;
    };
  }, [name, doc]);
  return wrong;
}

/** Its name is its own file's, so it is another one on every screen. */
function OwnName({ id }: { id: string }) {
  const { file, ...state } = useFile("widgets", id);
  const trouble = troubleOf(state);
  if (!state.doc) return null;
  return (
    <>
      <Name
        title={state.doc.title}
        onName={(title) => file.change((doc) => ({ ...doc, title }), { as: "title", isTyped: true })}
      />
      {trouble && <Note kind="alert">{trouble}</Note>}
    </>
  );
}

function Where({ places }: { places: readonly Place[] }) {
  if (places.length === 0) return <p className={styles.none}>No page has it yet.</p>;
  return (
    <ul className={styles.places}>
      {places.map(({ id, title, isTemplate, isEverywhere, pages }) => (
        <li key={id}>
          <b>{isTemplate ? `${title} (a template)` : title}</b>
          <Buttons>
            {isEverywhere && (
              <Button aria-label={`Open ${title}`} onClick={() => go("edit", id)}>
                Every page
              </Button>
            )}
            {pages.map((page) => (
              <Button
                key={page.id}
                aria-label={`Open ${page.title} of ${title}`}
                onClick={() => go("edit", id, page.id)}
              >
                {page.title}
              </Button>
            ))}
          </Buttons>
        </li>
      ))}
    </ul>
  );
}

interface Props {
  widget: Shown;
  doc: Widget;
  around: Around;
  worn: Pick<Screen, "theme" | "cards" | "font">;
  /** The name of the screen whose theme it wears. */
  name: string;
  onPut: (thing: Thing) => void;
  onCopy: () => void;
  onExport: () => void;
  onDelete: () => void;
  onClose: () => void;
}

/** One widget closely: how it looks, what it reads, and which pages have it. */
export function WidgetDetails({ widget, doc, around, worn, name, onPut, onCopy, onExport, onDelete, onClose }: Props) {
  const { name: own, title } = widget;
  const isMine = originOf(own) === "mine";
  const hasLooks = (doc.presets ?? []).length > 0;
  const [look, setLook] = useState(STANDARD);
  const connection = connectionFor(around, own);
  const looks = useMemo(() => {
    const { settings = [], presets = [] } = doc;
    const { width, height } = sizesOf(doc).usual;
    return [undefined, ...presets].map((preset) => {
      const chosen = wear(settings, presets, preset, undefined) as Card["settings"];
      const card: Card = {
        id: "one",
        widget: own,
        at: [0, 0, 1, 1],
        ...(connection && { connection }),
        ...(chosen && { settings: chosen }),
      };
      const about = { id: preset?.id ?? STANDARD, title: preset?.title ?? "Standard" };
      return { ...about, card, screen: oneCard(worn, card, width, height) };
    });
  }, [doc, own, connection, worn]);
  const now = looks.find(({ id }) => id === look) ?? looks[0];
  const places = useMemo(() => placesOfWidget(around, own), [around, own]);
  const wrong = useWrong(own, doc);
  if (!now) return null;
  return (
    <Details title={title} help={`widget:${own}`} about={whoseIs(own, around)} onClose={onClose}>
      <Group>
        {wrong && <Note kind="alert">Its file has a mistake: {wrong}</Note>}
        <Closely widget={doc} card={now.card} worn={worn} name={name} />
        {doc.about && <p>{doc.about}</p>}
        {isHeld(doc) && (
          <Note>
            <p>{NO_CHANGE}</p>
          </Note>
        )}
        {!isHeld(doc) && (
          <Buttons>
            <Button
              kind="main"
              icon="plus"
              onClick={() => onPut({ widget: own, title, connection, settings: now.card.settings })}
            >
              Put it on a page
            </Button>
            <Button icon="edit" onClick={() => go("builder", ...own.split("/"))}>
              Change it
            </Button>
            <Button icon="copy" onClick={onCopy}>
              {isMine ? "Copy" : "Make your own"}
            </Button>
            {isMine && !isEditor && <Button onClick={onExport}>Export this widget…</Button>}
            {isMine && <OwnButtons name={own} onDelete={onDelete} />}
          </Buttons>
        )}
        {isMine && !isHeld(doc) && <OwnName key={own} id={idOf(own)} />}
      </Group>
      {hasLooks && (
        <Group title="Presets">
          <Pictures label="Presets" name={name} options={looks} value={now.id} onValue={setLook} />
        </Group>
      )}
      <Shows widget={widget} around={around} />
      <Group title="Where it is">
        <Where places={places} />
      </Group>
    </Details>
  );
}

/** One of the user's own that can't be used: why, and what can still be done. */
export function BrokenOwn({ name, around, onDelete }: { name: string; around: Around; onDelete: () => void }) {
  const mistake = useMistake(name, "widgets");
  const isRead = around.widgets.get(name)?.doc !== undefined;
  const why = mistake
    ? `Its file has a mistake: ${mistake}`
    : isRead
      ? "Its file isn't one of a widget: a title or its settings aren't as they should be."
      : "Another program has its file.";
  return (
    <li>
      <span>
        <b>{idOf(name)}</b>
        <small>{why}</small>
      </span>
      <Buttons>
        <OwnButtons name={name} onDelete={onDelete} />
      </Buttons>
    </li>
  );
}
