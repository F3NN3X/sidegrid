import { type FormEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import type { Screen, WireDisplay, WireMonitors } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { ask } from "../server.ts";
import styles from "./new-screen.module.css";
import { Picture } from "./picture.tsx";
import { GONE, idFor, LONGEST, make, versionWhenBack } from "./server.ts";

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

interface Props {
  /** What a new one can be made from, by its name. */
  starts: { name: string; doc: Screen }[];
  displays: readonly WireDisplay[];
  /** The ids there are. */
  taken: ReadonlySet<string>;
  onClose: () => void;
  /** It is there. `display`: where it is to be shown. */
  onDone: (id: string, title: string, display?: string) => void;
}

/** A new screen begins with the size of what it is for. */
export function NewScreen({ starts, displays, taken, onClose, onDone }: Props) {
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
  const [busy, setBusy] = useState(false);
  /** Whether it is still shown: an answer can come long after. */
  const isOpen = useRef(true);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  const form = useId();
  const on = chosen ?? sizes[0]?.id;
  const { width, height } = sizes.find(({ id }) => id === on) ?? own;

  /** As they are in this size. */
  const sized = useMemo(
    () => starts.map(({ name, doc }) => ({ name, doc: { ...doc, size: { width, height } } })),
    [starts, width, height],
  );

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const title = String(new FormData(event.currentTarget).get("title") ?? "").trim() || "New screen";
    const id = idFor(title, taken);
    setBusy(true);
    setSaid("");
    const not = await make(id, title, { width, height }, from || undefined);
    if (not?.code === GONE) setSaid(`${not.say} Whether it is made is known when it does.`);
    // It can be there although no answer came. Then it is done, and a second one would be too many.
    const isThere = !not || (not.code === GONE && (await versionWhenBack(id)) !== undefined);
    if (!isOpen.current) return;
    setBusy(false);
    if (isThere) onDone(id, title, display || undefined);
    else setSaid(not.code === GONE ? "The server didn't get it. Try again." : not.say);
  };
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
      title="New screen"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" type="submit" form={form} disabled={busy || !monitors}>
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
              <span>Empty</span>
            </label>
            {sized.map(({ name, doc }) => (
              <label key={name} className={styles.start}>
                <input type="radio" name="from" checked={from === name} onChange={() => setFrom(name)} />
                <Picture className={styles.picture} name={name} screen={doc} />
                <span>{doc.title}</span>
              </label>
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
        {said && <Note kind="alert">{said}</Note>}
      </form>
    </Dialog>
  );
}
