// What a fader is drawn with besides a track and a handle: the ring of a dial, its value on it, and the colours of white light.
import type { Fader } from "../../../formats/types";
import type { Ring } from "../../actions/turn";
import type { Shown } from "../../scope";
import { type Palette, READ, readOnAll } from "../../theme/colors";
import { mark, say } from "../../write";
import { rampOf } from "./warmth";

export const STYLES = ["round", "cap", "segments", "fill", "dial"] as const;
type Style = (typeof STYLES)[number];

/** Whether it can be drawn so: it is, or a value decides it. */
const can = ({ look }: Fader, style: Style) => look?.style === style || look?.style?.includes(".") === true;

/** The value, written on it. */
const Says = () => (
  <div className="says" aria-hidden="true">
    <div>
      <span data-part="number" />
      <span data-part="unit" />
    </div>
  </div>
);
const says = (spec: Fader, style: Style) => spec.look?.number !== undefined && can(spec, style);

/** The track. On a field the value is written twice: on the whole of it, and over that on what is filled. */
export const Track = ({ spec }: { spec: Fader }) => (
  <div className="track">
    {says(spec, "fill") && <Says />}
    <i>{says(spec, "fill") && <Says />}</i>
  </div>
);

export const Dial = ({ spec }: { spec: Fader }) =>
  can(spec, "dial") && (
    <div className="turns">
      <div className="ring">
        <svg viewBox="0 0 100 100" aria-hidden="true">
          <circle className="round" cx="50" cy="50" r="42" pathLength="360" />
          <circle className="round lit" cx="50" cy="50" r="42" pathLength="360" />
        </svg>
        <i className="ramp" />
        <i className="hand" />
      </div>
      {says(spec, "dial") && <Says />}
    </div>
  );

/** Where a finger turns it, when it is a dial. */
export function ringOf(slide: HTMLElement): Ring | undefined {
  if (slide.getAttribute("data-style") !== "dial") return undefined;
  const { left, top, width, height } = slide.getBoundingClientRect();
  return { x: left + width / 2, y: top + height / 2, radius: Math.min(width, height) / 2 };
}

/** A colour as the browser says it, as it is written in a theme. Undefined for one that can be seen through. */
function hexOf(color: string): string | undefined {
  const parts = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(color)?.slice(1);
  return parts && `#${parts.map((one) => Number(one).toString(16).padStart(2, "0")).join("")}`;
}

/** The value on a fill or a dial. */
export function saying(slide: HTMLElement) {
  const all = [...slide.querySelectorAll<HTMLElement>(".says")];
  let read: unknown[] = [];
  /** Colours that can be read on what each of them stands on. `of` is all that can make those other ones. */
  const ink = (palette: Palette, ramp: string[] | undefined, isFill: boolean, of: unknown[]) => {
    if (of.length === read.length && of.every((one, i) => one === read[i])) return;
    const under = all.map((one) => {
      const own = isFill && hexOf(getComputedStyle(one.parentElement as Element).backgroundColor);
      return own ? [own] : [];
    });
    // Before the theme is on, nothing has a colour.
    if (isFill && !ramp && under.every((one) => one.length === 0)) return;
    read = of;
    all.forEach((one, i) => {
      const moved = isFill ? { ...palette, ...readOnAll(palette, ramp ?? under[i], 4.5) } : {};
      for (const role of READ) {
        if (moved[role]) one.style.setProperty(`--text-${role}`, moved[role]);
        else one.style.removeProperty(`--text-${role}`);
      }
    });
  };
  return {
    has: all.length > 0,
    ink,
    write(now: Shown) {
      for (const one of all) {
        const [number, unit] = one.querySelectorAll("span");
        say(number, now.text);
        say(unit, now.unit);
        one.style.setProperty("--length", String(Math.max(now.text.length + now.unit.length * 0.6, 2)));
      }
    },
  };
}

/** Its track in the colours of white light, from its lowest to its highest. */
export function warming(slide: HTMLElement) {
  let had = "";
  let colors: string[] | undefined;
  /** The colours along it, the same each time. Undefined: it is as any other. */
  return (isWarm: boolean, { low = 0, high = 100 }: Shown["ends"]): string[] | undefined => {
    const now = isWarm ? `${low} ${high}` : "";
    if (now === had) return colors;
    had = now;
    colors = isWarm ? rampOf(low, high) : undefined;
    mark(slide, "data-ramp", isWarm ? "" : undefined);
    if (colors) slide.style.setProperty("--ramp", colors.join(","));
    else slide.style.removeProperty("--ramp");
    return colors;
  };
}
