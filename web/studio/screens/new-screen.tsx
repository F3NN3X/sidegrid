import { type FormEvent, memo, useDeferredValue, useEffect, useId, useMemo, useState } from "react";
import type { Screen, WireDisplay, WireMonitors, WireValue } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { arrange } from "../draw/arrange/arrange.ts";
import { make } from "../draw/arrange/make.ts";
import { ArrangeNotes } from "../draw/arrange/notes.tsx";
import { awayWith, onTheirWay, useOnItsWay } from "../files/on-its-way.ts";
import { go } from "../frame/address.ts";
import { say } from "../frame/messages.tsx";
import { ask } from "../server.ts";
import styles from "./new-screen.module.css";
import { Picture } from "./picture.tsx";
import { idFor, LONGEST, makeEmpty } from "./server.ts";

interface Size {
  title: string;
  width: number;
  height: number;
}
const USUAL: Size[] = [
  { title: "Full HD", width: 1920, height: 1080 },
  { title: "Upright", width: 1080, height: 1920 },
  { title: "Wide", width: 1920, height: 480 },
];
const OTHER = "other";
/** As small and as large as a screen can be. */
const [LEAST, MOST] = [100, 16_384];
/** The largest side of the little shape beside a size, in px. */
const SHAPE = 26;

/** Undefined until it is known. */
function useMonitors(): Size[] | undefined {
  const [monitors, setMonitors] = useState<Size[]>();
  useEffect(() => {
    ask("/api/monitors")
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireMonitors).monitors : []))
      .catch(() => [])
      .then((all) => setMonitors(all.map((one, i) => ({ ...one, title: one.title || `Monitor ${i + 1}` }))));
  }, []);
  return monitors;
}

function Shape({ width, height }: Omit<Size, "title">) {
  const by = SHAPE / Math.max(width, height);
  return <i style={{ width: Math.max(3, width * by), height: Math.max(3, height * by) }} />;
}

interface Start {
  name: string;
  doc: Screen;
}
type Widgets = Readonly<Record<string, unknown>>;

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
const Tile = memo(function Tile({ start: { name, doc }, width, height, widgets, known, isOn, onChoose }: TileProps) {
  const found = useMemo(() => arrange(doc, { width, height }, widgets), [doc, width, height, widgets]);
  const about = useId();
  return (
    <label className={styles.start}>
      <input type="radio" name="from" aria-describedby={about} checked={isOn} onChange={() => onChoose(name)} />
      <Picture className={styles.picture} name={name} screen={"why" in found ? doc : found.screen} known={known} />
      <b>{doc.title}</b>
      <small id={about}>{doc.about}</small>
    </label>
  );
});

interface Props {
  /** What a new one can be made from, by its name. */
  starts: Start[];
  widgets: Widgets;
  /** What each value is. */
  known: readonly WireValue[];
  displays: readonly WireDisplay[];
  /** The ids there are. */
  taken: ReadonlySet<string>;
  onClose: () => void;
  /** It is there, also when this is closed by then. `display`: where it is to be shown. Whether all went well: then it is opened. */
  onDone: (id: string, title: string, display?: string) => Promise<boolean>;
}

/** A new screen begins with the size of what it is for. */
export function NewScreen({ starts, widgets, known, displays, taken, onClose, onDone }: Props) {
  const monitors = useMonitors();
  const sizes = [
    ...(monitors ?? []).map((one, i) => ({ ...one, id: `monitor ${i}` })),
    ...USUAL.filter((one) => !monitors?.some((m) => m.width === one.width && m.height === one.height)).map((one) => ({
      ...one,
      id: one.title,
    })),
  ];
  const [chosen, setChosen] = useState<string>();
  const [own, setOwn] = useState({ width: 1280, height: 720 });
  const [from, setFrom] = useState("");
  const [display, setDisplay] = useState("");
  const [said, setSaid] = useState("");
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  const form = useId();
  const on = chosen ?? sizes[0]?.id;
  const { width, height } = sizes.find(({ id }) => id === on) ?? own;

  // While a size is typed the pictures come after it.
  const [wide, high] = [useDeferredValue(width), useDeferredValue(height)];
  /** Those made for this shape first. */
  const sorted = useMemo(() => {
    const size = { width: wide, height: high };
    return starts.toSorted((a, b) => isOff(a, size) - isOff(b, size));
  }, [starts, wide, high]);
  const start = starts.find(({ name }) => name === from);
  /** It was deleted elsewhere, or its package was, while this is open. */
  const isGone = from !== "" && !start;
  const found = useMemo(
    () => start && arrange(start.doc, { width: wide, height: high }, widgets),
    [start, wide, high, widgets],
  );
  const why = found && "why" in found ? found.why : undefined;

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (isGone) return;
    const title = String(new FormData(event.currentTarget).get("title") ?? "").trim() || "New screen";
    const id = idFor(title, new Set([...taken, ...onTheirWay]));
    const size = { width, height };
    // The one that is shown can be of a size typed a moment ago.
    const last = start && arrange(start.doc, size, widgets);
    if (last && "why" in last) return setSaid(last.why);
    begin();
    setSaid("");
    onTheirWay.add(id);
    const not = await (start && last
      ? make({ from: start.name, to: id, title, size, widgets, screen: start.doc, found: last, onAway })
      : makeEmpty(id, title, size, onAway)
    ).finally(() => onTheirWay.delete(id));
    if (not) {
      if (!isOpen.current) return say(`${title} isn't made: ${not}`);
      end();
      return setSaid(`It isn't made: ${not}`);
    }
    // One that went meanwhile isn't in the list any more, which says "No display yet" then.
    const isWell = await onDone(id, title, displays.find((one) => one.id === display)?.id);
    if (!isOpen.current) return;
    onClose();
    if (isWell) go("edit", id);
  };
  const close = () => isHeld || onClose();
  const size = (key: "width" | "height", label: string) => (
    <Field label={label}>
      <NumberField
        value={own[key]}
        min={LEAST}
        max={MOST}
        onValue={(value) => setOwn((now) => ({ ...now, [key]: Math.round(value ?? now[key]) }))}
      />
    </Field>
  );
  return (
    <Dialog
      isWide
      title="New screen"
      onClose={close}
      foot={
        <>
          <Button onClick={onClose} disabled={isHeld}>
            {isAway ? "Close" : "Cancel"}
          </Button>
          <Button kind="main" type="submit" form={form} disabled={isBusy || !monitors || isGone || why !== undefined}>
            Make it
          </Button>
        </>
      }
    >
      <form id={form} className={styles.form} onSubmit={submit}>
        <Field label="Name">
          <Text name="title" maxLength={LONGEST} placeholder="New screen" />
        </Field>
        <fieldset className={styles.set}>
          <legend>What it is for</legend>
          <div className={styles.sizes}>
            {sizes.map((one) => (
              <label key={one.id} className={styles.tile}>
                <input type="radio" name="size" checked={on === one.id} onChange={() => setChosen(one.id)} />
                <span className={styles.shape}>
                  <Shape {...one} />
                </span>
                <span className={styles.words}>
                  <b>{one.title}</b>
                  <small>
                    {one.width} × {one.height}
                    {one.id.startsWith("monitor") && ", on this PC"}
                  </small>
                </span>
              </label>
            ))}
            <label className={styles.tile}>
              <input type="radio" name="size" checked={on === OTHER} onChange={() => setChosen(OTHER)} />
              <span className={styles.shape}>
                <Shape {...own} />
              </span>
              <span className={styles.words}>
                <b>Another size</b>
                <small>A tablet, or a panel</small>
              </span>
            </label>
          </div>
          {on === OTHER && (
            <div className={styles.own}>
              {size("width", "Width (px)")}
              {size("height", "Height (px)")}
            </div>
          )}
        </fieldset>
        <fieldset className={styles.set}>
          <legend>Start with</legend>
          <div className={styles.starts}>
            <label className={styles.start}>
              <input type="radio" name="from" checked={from === ""} onChange={() => setFrom("")} />
              <span className={styles.picture}>
                <Icon name="plus" />
              </span>
              <b>Empty</b>
              <small>A page to put your own widgets on.</small>
            </label>
            {sorted.map((one) => (
              <Tile
                key={one.name}
                start={one}
                width={wide}
                height={high}
                widgets={widgets}
                known={known}
                isOn={from === one.name}
                onChoose={setFrom}
              />
            ))}
          </div>
        </fieldset>
        {displays.length > 0 && (
          <Field label="Show it on">
            <Choice
              value={display}
              options={[
                { value: "", title: "No display yet" },
                ...displays.map((one) => ({ value: one.id, title: one.title })),
              ]}
              onChange={(event) => setDisplay(event.target.value)}
            />
          </Field>
        )}
        {(isGone || found || isAway || said) && (
          <div className={styles.notes}>
            {isGone && (
              <Note kind="alert">What you chose isn't there any more. Choose something else to start with.</Note>
            )}
            {found && !("why" in found) && <ArrangeNotes found={found} widgets={widgets} />}
            {why && <Note kind="alert">{why}</Note>}
            {isAway && <Note kind="alert">{awayWith("the screen")}</Note>}
            {said && <Note kind="alert">{said}</Note>}
          </div>
        )}
      </form>
    </Dialog>
  );
}
