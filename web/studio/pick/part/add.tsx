import { type KeyboardEvent, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Element, IconName, Screen, Widget } from "../../../formats/types.ts";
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
export function AddDialog({ widget, around, worn, on, chosen, root, onAdd, onClose }: Props) {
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
  const madeOf = (kind: string) => fresh(kind, { known, can, icon, fields });
  const offered = all.filter(({ kind }) => madeOf(kind));
  const others = all.filter((one) => !offered.includes(one));
  const tiles = useRef<HTMLDivElement>(null);
  // Enter takes one at once, and the arrows go on from there.
  useLayoutEffect(() => tiles.current?.querySelector("button")?.focus(), []);
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const tiles = [...event.currentTarget.querySelectorAll("button")];
    const at = tiles.indexOf(document.activeElement as HTMLButtonElement);
    tiles[(at + step + tiles.length) % tiles.length]?.focus();
  };
  return (
    <Dialog title="Add a part" isWide onClose={onClose}>
      {goals.length > 1 && (
        <Segments
          label="Where it goes"
          options={goals.map((one, i) => ({ value: String(i), title: inWords(widget, one) }))}
          value={number}
          onValue={setNumber}
        />
      )}
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset is for a form. */}
      <div ref={tiles} className={styles.parts} role="group" aria-label="Kinds of parts" onKeyDown={onKeyDown}>
        {offered.map(({ kind, title, about, sample }) => (
          <button
            key={kind}
            type="button"
            data-kind={kind}
            onClick={() => {
              const made = madeOf(kind);
              if (goal && made) onAdd(goal, made);
            }}
          >
            {sample ? <Small name={on} {...sample} /> : <span className={styles.none} />}
            <b>{title}</b>
            <small>{about}</small>
          </button>
        ))}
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
