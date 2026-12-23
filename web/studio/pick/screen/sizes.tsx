// What size a screen is made in: that of a monitor of this PC, a usual one, or any other.
import { useEffect, useState } from "react";
import type { WireMonitor, WireMonitors } from "../../../formats/types.ts";
import { Field } from "../../../ui/field.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { ask, onServer } from "../../server.ts";
import styles from "./screen.module.css";

export interface Size {
  title: string;
  width: number;
  height: number;
}
const USUAL: Size[] = [
  { title: "Full HD", width: 1920, height: 1080 },
  { title: "Upright", width: 1080, height: 1920 },
  { title: "Wide", width: 1920, height: 480 },
];
/** One that is typed. */
export const OTHER = "other";
/** As small and as large as a screen can be. */
const [LEAST, MOST] = [100, 16_384];
/** The largest side of the little shape beside a size, in px. */
const SHAPE = 26;

/** Undefined until it is known: the page can be there before it may ask, and the server can be away. */
export function useMonitors(): WireMonitor[] | undefined {
  const [monitors, setMonitors] = useState<WireMonitor[]>();
  useEffect(() => {
    let isOver = false;
    const stop = onServer(async () => {
      const answer = await ask("/api/monitors").catch(() => undefined);
      if (!answer || answer.status === 401) return;
      const all = answer.ok ? ((await answer.json()) as WireMonitors).monitors : [];
      // Those that are chosen from stay as they are.
      if (!isOver)
        setMonitors((before) => before ?? all.map((one, i) => ({ ...one, title: one.title || `Monitor ${i + 1}` })));
    });
    return () => {
      isOver = true;
      stop();
    };
  }, []);
  return monitors;
}

function Shape({ width, height }: Omit<Size, "title">) {
  const by = SHAPE / Math.max(width, height);
  return <i style={{ width: Math.max(3, width * by), height: Math.max(3, height * by) }} />;
}

export interface Sized extends Size {
  id: string;
}

export const monitorsOf = <T extends Size>(monitors: T[] = []): (T & Sized)[] =>
  monitors.map((one, i) => ({ ...one, id: `monitor ${i}` }));

/** The usual ones, but for those that a monitor has. */
export const usualOf = (monitors: Size[] = []): Sized[] =>
  USUAL.filter((one) => !monitors.some((m) => m.width === one.width && m.height === one.height)).map((one) => ({
    ...one,
    id: one.title,
  }));

interface Props {
  legend: string;
  sizes: readonly Sized[];
  /** The id of the one that is chosen, or OTHER. */
  value: string | undefined;
  onValue: (id: string) => void;
  /** The one that is typed. Left out: none can be. */
  own?: Omit<Size, "title">;
  onOwn?: (change: (now: Omit<Size, "title">) => Omit<Size, "title">) => void;
}

export function Sizes({ legend, sizes, value, onValue, own, onOwn }: Props) {
  const typed = (key: "width" | "height", label: string) =>
    own && (
      <Field label={label}>
        <NumberField
          value={own[key]}
          min={LEAST}
          max={MOST}
          onValue={(next) => onOwn?.((now) => ({ ...now, [key]: Math.round(next ?? now[key]) }))}
        />
      </Field>
    );
  return (
    <fieldset className={styles.set}>
      <legend>{legend}</legend>
      <div className={styles.sizes}>
        {sizes.map((one) => (
          <label key={one.id} className={styles.tile}>
            <input type="radio" name="size" checked={value === one.id} onChange={() => onValue(one.id)} />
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
        {own && (
          <label className={styles.tile}>
            <input type="radio" name="size" checked={value === OTHER} onChange={() => onValue(OTHER)} />
            <span className={styles.shape}>
              <Shape {...own} />
            </span>
            <span className={styles.words}>
              <b>Another size</b>
              <small>A tablet, or a panel</small>
            </span>
          </label>
        )}
      </div>
      {value === OTHER && (
        <div className={styles.own}>
          {typed("width", "Width (px)")}
          {typed("height", "Height (px)")}
        </div>
      )}
    </fieldset>
  );
}
