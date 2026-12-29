// The user's shared parts: how each looks, how many widgets use it, and what can be done with it.
import { useMemo } from "react";
import type { Screen, Widget } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Empty } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { oneCard } from "../draw/one.ts";
import { Small } from "../draw/small.tsx";
import { idOf } from "../files/own.ts";
import { go } from "../frame/address.ts";
import { asWidget, drawnAlone } from "../pick/part/shared.ts";
import styles from "./shared.module.css";

const SAMPLE = "mine/part";
const [WIDE, HIGH] = [280, 200];

const uses = (count: number) =>
  count === 0 ? "Not used yet" : `Used in ${count} ${count === 1 ? "widget" : "widgets"}`;

interface Props {
  around: Around;
  worn: Pick<Screen, "theme" | "cards" | "font">;
  /** Of the screen that it is drawn for. */
  name: string;
  onDelete: (id: string, title: string) => void;
}

export function SharedParts({ around, worn, name, onDelete }: Props) {
  const { pieces, usedIn } = around;
  const all = useMemo(
    () =>
      [...pieces].map(([id, { doc }]) => {
        const widget = doc && ({ icon: "box", ...(drawnAlone(asWidget(doc)) as object) } as Widget);
        const screen = oneCard(worn, { id: "one", widget: SAMPLE, at: [0, 0, 1, 1] }, WIDE, HIGH);
        return { id, title: doc?.title ?? id, sample: widget && { screen, widgets: { [SAMPLE]: widget } } };
      }),
    [pieces, worn],
  );
  if (all.length === 0)
    return (
      <Empty icon="widgets" title="No shared parts">
        <p>Edit a widget of your own, select a part and choose “Make shared part…”.</p>
      </Empty>
    );
  return (
    <ul className={styles.shared} aria-label="Shared parts">
      {all.map(({ id, title, sample }) => (
        <li key={id}>
          {sample ? <Small name={name} {...sample} /> : <span className={styles.none} />}
          <b>{title}</b>
          <small>{sample ? uses(usedIn[id]?.length ?? 0) : "Its file can't be read"}</small>
          <Buttons>
            <Button disabled={!sample} aria-label={`Edit ${title}`} onClick={() => go("builder", "shared", id)}>
              Edit
            </Button>
            <Button kind="bare" icon="trash" tip={`Delete ${title}`} onClick={() => onDelete(id, title)} />
          </Buttons>
        </li>
      ))}
    </ul>
  );
}

interface AskedProps {
  title: string;
  /** The names of the widgets that have it. */
  used: readonly string[];
  /** There is something to leave in them. */
  isWhole: boolean;
  around: Around;
  onYes: () => void;
  onNo: () => void;
}

/** Asked before one goes: which widgets have it, and what stays in them. */
export function DeleteShared({ title, used, isWhole, around, onYes, onNo }: AskedProps) {
  const [who, they] =
    used.length === 1 ? ["1 widget uses it.", "It keeps"] : [`${used.length} widgets use it.`, "They keep"];
  return (
    <Dialog
      title={`Delete ${title}?`}
      onClose={onNo}
      foot={
        <>
          <Button onClick={onNo}>Keep</Button>
          <Button kind="bad" onClick={onYes}>
            Delete
          </Button>
        </>
      }
    >
      {used.length > 0 && (
        <>
          <p>{`${who} ${isWhole ? `${they} a copy of it.` : "Its file can't be read, so they can't keep a copy of it."}`}</p>
          <ul className={styles.used}>
            {used.map((name) => (
              <li key={name}>{around.widgets.get(name)?.doc?.title ?? idOf(name)}</li>
            ))}
          </ul>
        </>
      )}
      <p>You can undo this until you close this window.</p>
    </Dialog>
  );
}
