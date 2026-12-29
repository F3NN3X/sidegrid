import { type KeyboardEvent, type ReactNode, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Element, IconName, Piece, Screen, Widget } from "../../../formats/types.ts";
import { Dialog } from "../../../ui/dialog.tsx";
import { Segments } from "../../../ui/segments.tsx";
import type { Around } from "../../draw/around.ts";
import { oneCard } from "../../draw/one.ts";
import { Small } from "../../draw/small.tsx";
import { isEditor, NO_ADDRESS } from "../../editor.ts";
import styles from "./add.module.css";
import { ABOUT, fresh } from "./fresh.ts";
import { type Goal, inWords, isBox, listAt } from "./move.ts";
import { KINDS, listOf, type Part, partAt, type Spec } from "./parts.ts";
import { asWidget, drawnAlone, placeFor } from "./shared.ts";
import { useFields } from "./words.ts";

interface Props {
  widget: Widget;
  around: Around;
  /** What the pictures wear. */
  worn: Pick<Screen, "theme" | "cards" | "font">;
  on: string;
  /** It goes beside this one, or into it. Undefined: into the arrangement that stands at `root`. */
  chosen: Part | undefined;
  root: string;
  /** The user's shared parts, where one can be put. */
  pieces?: ReadonlyMap<string, { doc?: Piece }>;
  onAdd: (goal: Goal, made: Spec) => void;
  onClose: () => void;
}

const SAMPLE = "mine/part";
/** A picture that comes from a value can be missing now, and shows nothing then. These stand for it. */
const STANDS: Readonly<Record<string, IconName>> = { image: "picture", art: "cloud" };
const [WIDE, HIGH] = [220, 124];
/** Another PC adds no web page. */
const KINDS_HERE = Object.entries(ABOUT).filter(([kind]) => !(isEditor && kind === "web"));

/** Where a new part can go. The first is the one that is meant most often. */
function goalsOf(widget: Widget, chosen: Part | undefined, root: string): Goal[] {
  const at = chosen?.at ?? root;
  const spec = partAt(widget, at)?.spec;
  if (!spec) return [];
  if (isBox(spec)) return [{ at, side: "in" }, ...(listAt(at) ? ([{ at, side: "after" }] as const) : [])];
  const across = listAt(at)?.way === "row" ? "below" : "right";
  return [
    { at, side: "after" },
    { at, side: "before" },
    { at, side: across },
  ];
}

/** Every kind of part there is, as it looks with a value of now. A press puts it there. */
export function AddDialog({ widget, around, worn, on, chosen, root, pieces, onAdd, onClose }: Props) {
  const goals = useMemo(() => goalsOf(widget, chosen, root), [widget, chosen, root]);
  const [number, setNumber] = useState("0");
  const goal = goals[Number(number)] ?? goals[0];
  const fields = useFields(goal && listOf(widget, goal.at));
  const { known, can } = around;
  const icon = widget.icon as IconName;
  const all = useMemo(
    () =>
      KINDS_HERE.map(([kind, about]) => {
        // What says something of one in a list has nothing to say in a picture.
        const made = fresh(kind, { known, can, icon, fields: {} });
        // A name has no room in a gauge this small.
        const own = kind === "gauge" && made ? { ...made, label: "" } : made;
        const view = made && STANDS[kind] ? { symbol: STANDS[kind], size: "XXL", grow: 1 } : own;
        const sample = { format: 1, title: "Part", icon, view: view as Element } as Widget;
        const screen = oneCard(worn, { id: "one", widget: SAMPLE, at: [0, 0, 1, 1] }, WIDE, HIGH);
        return { kind, about, title: KINDS[kind] ?? kind, sample: view && { screen, widgets: { [SAMPLE]: sample } } };
      }),
    [known, can, icon, worn],
  );
  const shared = useMemo(
    () =>
      [...(pieces ?? [])].flatMap(([id, { doc }]) => {
        if (!doc) return [];
        // It has more in it than one part.
        const screen = oneCard(worn, { id: "one", widget: SAMPLE, at: [0, 0, 1, 1] }, WIDE * 1.5, HIGH * 1.5);
        const widgets = { [SAMPLE]: { icon, ...(drawnAlone(asWidget(doc)) as object) } as Widget };
        return [{ id, doc, sample: { screen, widgets } }];
      }),
    [pieces, worn, icon],
  );
  const madeOf = (kind: string) => fresh(kind, { known, can, icon, fields });
  const offered = all.filter(({ kind }) => madeOf(kind));
  const others = all.filter((one) => !offered.includes(one));
  const body = useRef<HTMLDivElement>(null);
  // Enter takes one at once, and the arrows go on from there.
  useLayoutEffect(() => body.current?.querySelector<HTMLElement>('[aria-label="Part types"] button')?.focus(), []);
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const tiles = [...event.currentTarget.querySelectorAll("button")];
    const at = tiles.indexOf(document.activeElement as HTMLButtonElement);
    tiles[(at + step + tiles.length) % tiles.length]?.focus();
  };
  const group = (label: string, tiles: ReactNode) => (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is for a form.
    <div className={styles.parts} role="group" aria-label={label} onKeyDown={onKeyDown}>
      {tiles}
    </div>
  );
  const put = (made: Spec | undefined) => {
    if (goal && made) onAdd(goal, made);
  };
  return (
    <Dialog title="Add a part" isWide onClose={onClose}>
      {goals.length > 1 && (
        <Segments
          label="Position"
          options={goals.map((one, i) => ({ value: String(i), title: inWords(widget, one) }))}
          value={number}
          onValue={setNumber}
        />
      )}
      <div ref={body} className={styles.groups}>
        {shared.length > 0 && (
          <>
            <h3>Shared parts</h3>
            {group(
              "Shared parts",
              shared.map(({ id, doc, sample }) => (
                <button key={id} type="button" data-shared={id} onClick={() => put(placeFor(id, doc))}>
                  <Small name={on} {...sample} />
                  <b>{doc.title}</b>
                </button>
              )),
            )}
            <h3>New parts</h3>
          </>
        )}
        {group(
          "Part types",
          offered.map(({ kind, title, about, sample }) => (
            <button key={kind} type="button" data-kind={kind} onClick={() => put(madeOf(kind))}>
              {sample ? <Small name={on} {...sample} /> : <span className={styles.none} />}
              <b>{title}</b>
              <small>{about}</small>
            </button>
          )),
        )}
      </div>
      {others.length > 0 && (
        <small className={styles.others}>
          {`Nothing here gives a value for these now: ${others.map(({ title }) => title).join(", ")}.`}
        </small>
      )}
      {isEditor && <small className={styles.others}>{NO_ADDRESS}</small>}
    </Dialog>
  );
}
