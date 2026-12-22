import { type FormEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Small } from "../../draw/small.tsx";
import { useFile } from "../../files/use.ts";
import { idFor, LONGEST, MINE } from "../../files/whole.ts";
import { go } from "../../frame/address.ts";
import { say } from "../../frame/messages.tsx";
import { type Editing, titleOf } from "../editing.ts";
import { arrange } from "./arrange.ts";
import { make, showOn } from "./make.ts";
import styles from "./shapes.module.css";
import { type Shape, sizeOf } from "./sizes.tsx";

/** What is added to its name, so the two are told apart. */
const nameFor = (title: string, { width, height }: Shape) => {
  const more = height > width ? " upright" : ` ${sizeOf({ width, height })}`;
  return title.slice(0, LONGEST - more.length) + more;
};

/** Names of copies that are on their way: the dialog can be closed and opened again meanwhile. */
const onTheirWay = new Set<string>();

/** Shows how the screen would be arranged for this size, and makes that a screen of its own. */
export function ArrangeQuestion({ edit, size, onClose }: { edit: Editing; size: Shape; onClose: () => void }) {
  const { id, screen, around, drawn } = edit;
  const { widgets } = drawn.own;
  const found = useMemo(() => arrange(screen, size, widgets), [screen, size, widgets]);
  const { file: displays, doc } = useFile("displays");
  const [display, setDisplay] = useState("");
  const [said, setSaid] = useState("");
  const [busy, setBusy] = useState(false);
  const [isAway, setAway] = useState(false);
  const form = useId();
  /** Whether it is still open: another section can be, when the answer comes. */
  const isOpen = useRef(true);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if ("why" in found) return;
    const title = String(new FormData(event.currentTarget).get("title") ?? "").trim() || nameFor(screen.title, size);
    const taken = new Set([
      ...onTheirWay,
      ...[...around.screens.keys()].flatMap((one) => (one.startsWith(MINE) ? [one.slice(MINE.length)] : [])),
    ]);
    const to = idFor(title, taken, "screen");
    setBusy(true);
    setSaid("");
    onTheirWay.add(to);
    const asked = { from: id, to, title, size, widgets, screen, found, onAway: () => setAway(true) };
    const why = await make(asked).finally(() => onTheirWay.delete(to));
    if (why) {
      if (!isOpen.current) return say(`${title} isn't made: ${why}`);
      setBusy(false);
      setAway(false);
      return setSaid(`It isn't made: ${why}`);
    }
    const its = doc?.displays.find((one) => one.id === display);
    if (its) displays.change(showOn(its.id, to));
    const isShown = its !== undefined && (await displays.flush());
    if (its && !isShown) say(`${title} is made. ${its.title} can't show it now: choose it under Screens.`);
    else
      say(isShown ? `${title} is made, and ${its.title} shows it.` : `${title} is made. ${screen.title} is as it was.`);
    if (!isOpen.current) return;
    onClose();
    go("edit", to);
  };
  /** Not while the copy is on its way: it would be made all the same. But nobody has to wait for a server that is away. */
  const isHeld = busy && !isAway;
  const close = () => isHeld || onClose();
  const isUpright = size.height > size.width;
  return (
    <Dialog
      isWide
      title={`Arrange for ${sizeOf(size)}`}
      onClose={close}
      foot={
        <>
          <Button onClick={onClose} disabled={isHeld}>
            {isAway ? "Close" : "Cancel"}
          </Button>
          <Button kind="main" type="submit" form={form} disabled={busy || "why" in found}>
            Make the copy
          </Button>
        </>
      }
    >
      <p>{`This makes a copy with every widget on it. ${screen.title} stays as it is, and what you change in one isn't changed in the other.`}</p>
      {isAway && (
        <Note kind="alert">
          Sidegrid doesn't answer. You can close this: when it answers again, you are told whether the copy is made.
        </Note>
      )}
      {said && <Note kind="alert">{said}</Note>}
      {"why" in found ? (
        <Note kind="alert">{found.why}</Note>
      ) : (
        <>
          <form id={form} className={styles.sides} onSubmit={submit}>
            <Field label="Name">
              <Text name="title" maxLength={LONGEST} defaultValue={nameFor(screen.title, size)} />
            </Field>
            <Field label="Show it on">
              <Choice
                value={display}
                options={[
                  { value: "", title: "No display yet" },
                  ...(doc?.displays ?? []).map((one) => ({ value: one.id, title: one.title })),
                ]}
                onChange={({ target }) => setDisplay(target.value)}
              />
            </Field>
          </form>
          {found.split.map(({ title, pages }, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: two pages can have the same title, and the list is made as a whole.
            <Note key={i}>{`${title} has no room for all of its widgets in this size, so it is ${pages} pages.`}</Note>
          ))}
          {found.small.length > 0 && (
            <Note kind="alert">
              {`This size is too small for ${found.small.map((card) => titleOf(card, edit)).join(", ")}, even on a page alone.`}
            </Note>
          )}
          <ul className={isUpright ? `${styles.pages} ${styles.upright}` : styles.pages}>
            {found.screen.pages.map((page) => (
              <li key={page.id}>
                <Small name={MINE + id} screen={found.screen} page={page.id} />
                <span>{page.title}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </Dialog>
  );
}
