import { useState } from "react";
import type { Pinned, Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { overlapsOf } from "../../draw/cards.ts";
import type { State } from "../../files/document.ts";
import { settled } from "../../files/settled.ts";
import { files } from "../../files/use.ts";
import { say } from "../../frame/messages.tsx";
import type { Editing } from "../editing.ts";
import { besideIn, bring, renamed } from "./beside.ts";
import { hasPage, layerFrom, layerOn } from "./changes.ts";
import { railTitle } from "./items.ts";
import styles from "./pinned.module.css";

const MINE = "mine/";

/** The user's other screens that are as large as this one. */
export function othersOf({ id, screen, around }: Editing): { id: string; doc: Screen }[] {
  return [...around.screens.values()].flatMap(({ name, doc }) => {
    const own = name.slice(MINE.length);
    const isLike = doc && doc.size.width === screen.size.width && doc.size.height === screen.size.height;
    return isLike && name.startsWith(MINE) && own !== id ? [{ id: own, doc }] : [];
  });
}

/** What people call it, on whatever screen it is. */
const nameIn =
  ({ around, screen }: Editing) =>
  (item: Pinned): string => {
    const { name, rail, title, widget = "" } = item;
    return name || (rail ? railTitle(item, screen) : title || around.widgets.get(widget)?.doc?.title || widget);
  };

const AWAY = "the server doesn't answer";
const isSaved = ({ is }: State<Screen>) => is === "saved" || is === "late";
/** What is wrong with it, or why the server has it not. */
const whyOf = ({ findings, why }: State<Screen>) => findings.find(({ level }) => level === "error")?.problem ?? why;

/** Pins the same on that screen. `why`: it isn't, and all is as it was there. Else what was left out, and why. */
async function putOn(id: string, edit: Editing): Promise<{ why: string } | { left: string[] }> {
  const nameOf = nameIn(edit);
  const file = files.open("screens", id, undefined, overlapsOf);
  // It is only read again while somebody listens.
  const stop = file.listen(() => {});
  const waits = () => false;
  try {
    await file.flush();
    const read = await settled(file, { waits });
    if (read.is === "refused") return { why: "its last changes have mistakes, so put those right first" };
    if (!read.doc || !isSaved(read)) return { why: read.why ?? AWAY };
    const { doc } = read;
    const come = edit.screen.pinned?.filter((item) => hasPage(item, doc)) ?? [];
    const names = await bring(edit.id, id, besideIn(come));
    const isWhole = (item: Pinned) => besideIn(item).every((name) => names.has(name));
    const from = { ...edit.screen, pinned: renamed(come.filter(isWhole), names) };
    const { next, left } = layerOn(from, file.state().doc ?? doc);
    const not = [
      ...come.filter((item) => !isWhole(item)).map((item) => `${nameOf(item)}, because its picture can't be copied`),
      ...left.map((item) => `${nameOf(item)}, because it has no room there`),
    ];
    if (!next)
      return {
        why:
          not.length > 0
            ? `nothing can be pinned there: ${not.join("; ")}`
            : "it has none of the pages that this is pinned to",
      };
    const made = file.change(layerFrom(from));
    const now = await settled(file, { waits });
    if (isSaved(now)) return { left: not };
    made.takeBack();
    await settled(file, { waits });
    return { why: whyOf(now) ?? AWAY };
  } finally {
    stop();
  }
}

/** One sentence, whether the server ended it or not. */
const sentence = (words: string) => `${words.replace(/\.$/, "")}.`;

/** What goes there for it, also what is locked. */
function goes(pinned: readonly Pinned[], nameOf: (item: Pinned) => string): string {
  if (pinned.length === 0) return "Nothing is pinned there";
  const words = pinned.length === 1 ? "1 pinned thing goes for it" : `${pinned.length} pinned things go for it`;
  const locked = pinned.filter((item) => item.locked).map(nameOf);
  return locked.length === 0 ? words : `${words}, though locked: ${locked.join(", ")}`;
}

/** Says on which screens the same is pinned then, and what goes there for it. */
export function Share({ edit, onClose }: { edit: Editing; onClose: () => void }) {
  const [all] = useState(() => othersOf(edit));
  const [chosen, setChosen] = useState<readonly string[]>(() => all.map(({ id }) => id));
  const [isBusy, setBusy] = useState(false);
  const own = all.filter(({ id }) => chosen.includes(id));
  const use = async () => {
    setBusy(true);
    let done = 0;
    const not: string[] = [];
    for (const { id, doc } of own) {
      const put = await putOn(id, edit);
      if ("why" in put) not.push(sentence(`${doc.title} stays as it was: ${put.why}`));
      else {
        done++;
        if (put.left.length > 0) not.push(`Left out on ${doc.title}: ${put.left.join("; ")}.`);
      }
    }
    const on = done === 1 ? "1 other screen" : `${done} other screens`;
    const words = done > 0 ? [`The same is pinned on ${on} now. Ctrl+Z on each takes it back.`] : [];
    say([...words, ...not].join(" "));
    onClose();
  };
  return (
    <Dialog
      title="Pin the same on other screens"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" disabled={own.length === 0 || isBusy} onClick={use}>
            Pin it there
          </Button>
        </>
      }
    >
      <fieldset className={styles.screens}>
        <legend>{`Your other screens of ${edit.screen.size.width} × ${edit.screen.size.height}`}</legend>
        {all.map(({ id, doc: { title, pinned = [] } }) => (
          <Tick
            key={id}
            checked={chosen.includes(id)}
            onChange={({ target }) =>
              setChosen((now) => (target.checked ? [...now, id] : now.filter((one) => one !== id)))
            }
          >
            <span className={styles.name}>
              {title}
              <small>{goes(pinned, nameIn(edit))}</small>
            </span>
          </Tick>
        ))}
      </fieldset>
      <Note>
        <p>
          What is pinned only to pages that a screen hasn't got is left out there, and so is a tap or a key that opens
          such a page.
        </p>
      </Note>
    </Dialog>
  );
}
