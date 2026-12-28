// What a new screen begins as: empty, or one of those that are ready, as it would be in this size.
import { memo, useId, useMemo } from "react";
import type { WireValue } from "../../../formats/types.ts";
import { Icon } from "../../../ui/icon.tsx";
import type { Around } from "../../draw/around.ts";
import { arrange } from "../../draw/arrange/arrange.ts";
import type { Start } from "../../draw/arrange/make.ts";
import { Picture } from "../../draw/picture.tsx";
import { whoseIs } from "../../draw/whose.ts";
import { MINE } from "../../files/whole.ts";
import styles from "./screen.module.css";
import type { Size } from "./sizes.tsx";

type Widgets = Readonly<Record<string, unknown>>;

/** The user's own templates, and the screens of packages and of Sidegrid. */
export function startsOf(around: Around): Start[] {
  const all = [...around.screens.values()].flatMap(({ name, doc }) => (doc ? [{ name, doc }] : []));
  const isMine = ({ name }: Start) => name.startsWith(MINE);
  const starts = [...all.filter((one) => isMine(one) && one.doc.template), ...all.filter((one) => !isMine(one))];
  const isMixed = starts.some(({ name }) => !name.startsWith("sidegrid/"));
  return isMixed ? starts.map((one) => ({ ...one, whose: whoseIs(one.name, around) })) : starts;
}

export const widgetsOf = ({ widgets }: Around): Widgets =>
  Object.fromEntries([...widgets].flatMap(([name, { doc }]) => (doc ? [[name, doc]] : [])));

/** How far the shape of a display is from the one it was made for: 0 is the same. */
const isOff = ({ doc }: Start, { width, height }: Omit<Size, "title">) =>
  Math.abs(Math.log(width / height / (doc.size.width / doc.size.height)));

interface TileProps {
  start: Start;
  width: number;
  height: number;
  widgets: Widgets;
  known: readonly WireValue[];
  isOn: boolean;
  onChoose: (name: string) => void;
}

/** One to start with, as it would be on this display, with made-up values: on the first day nothing is connected. Arranging takes a moment, so it is done again only for another size. */
const Tile = memo(function Tile({
  start: { name, doc, whose },
  width,
  height,
  widgets,
  known,
  isOn,
  onChoose,
}: TileProps) {
  const found = useMemo(() => arrange(doc, { width, height }, widgets), [doc, width, height, widgets]);
  const about = useId();
  return (
    <label className={styles.start}>
      <input type="radio" name="from" aria-describedby={about} checked={isOn} onChange={() => onChoose(name)} />
      <Picture className={styles.picture} name={name} screen={"why" in found ? doc : found.screen} known={known} />
      <b>{doc.title}</b>
      <small id={about}>{[whose, doc.about].filter(Boolean).join(". ")}</small>
    </label>
  );
});

interface Props {
  starts: readonly Start[];
  widgets: Widgets;
  /** What each value is. */
  known: readonly WireValue[];
  width: number;
  height: number;
  legend?: string;
  /** The one that comes before the others. Left out: the shape alone says which. */
  first?: string;
  /** The name of the one that is chosen. Empty: none of them. */
  value: string;
  onValue: (name: string) => void;
}

export function Starts({ starts, widgets, known, width, height, legend = "Start with", first, value, onValue }: Props) {
  /** After that those made for this shape. */
  const sorted = useMemo(() => {
    const place = (one: Start) => (one.name === first ? -1 : isOff(one, { width, height }));
    return starts.toSorted((a, b) => place(a) - place(b));
  }, [starts, width, height, first]);
  return (
    <fieldset className={styles.set}>
      <legend>{legend}</legend>
      <div className={styles.starts}>
        <label className={styles.start}>
          <input type="radio" name="from" checked={value === ""} onChange={() => onValue("")} />
          <span className={styles.picture}>
            <Icon name="plus" />
          </span>
          <b>Blank</b>
          <small>Start with an empty page and add widgets.</small>
        </label>
        {sorted.map((one) => (
          <Tile
            key={one.name}
            start={one}
            isOn={value === one.name}
            onChoose={onValue}
            {...{ width, height, widgets, known }}
          />
        ))}
      </div>
    </fieldset>
  );
}
