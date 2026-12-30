import { type CSSProperties, useContext, useEffect, useMemo, useRef } from "react";
import type { Spectrum, SpectrumLook } from "../../../formats/types";
import type { Scope } from "../../scope";
import { Behind, Covered, Dark } from "../../seen";
import { TINTED } from "../../theme/tint";
import type { Outfit } from "../../theme/wardrobe";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { isCalm, numberOf, switchOf, wordOf } from "../sound/given";
import { Bars, fromOf, type How, LINES, type OwnLook, SPACES } from "./bars";
import { DRAW } from "./draw";
import { LOUDEST, QUIETEST } from "./shape";

const words = <T extends object>(all: T) => Object.keys(all) as (keyof T)[];
const [STYLES, ROOMS, THICK] = [words(DRAW), words(SPACES), words(LINES)];
const ENDS = ["square", "round", "pill"] as const;
const FROM = ["foot", "top", "left"] as const;
const COLORINGS = `one across up round levels ramp thermal viridis magma ice synth mono`.split(" ") as NonNullable<
  OwnLook["coloring"]
>[];
const GLOWS = ["none", "soft", "strong"] as const;

/** What the widget says of the drawing. A word that isn't one of them, such as theme, leaves it to the theme. */
function lookOf(spec: SpectrumLook | undefined, scope: Scope): (look: Look) => OwnLook | undefined {
  if (!spec) return () => undefined;
  const [style, ends] = [wordOf(scope, spec.style, STYLES), wordOf(scope, spec.ends, ENDS)];
  const [space, line] = [wordOf(scope, spec.space, ROOMS), wordOf(scope, spec.line, THICK)];
  const [from, coloring] = [wordOf(scope, spec.from, FROM), wordOf(scope, spec.coloring, COLORINGS)];
  const smooth = switchOf(scope, spec.smooth);
  const [marks, glow] = [spec.marks, wordOf(scope, spec.glow, GLOWS)];
  const readMarks = marks?.includes(".") ? scope.raw(marks) : () => ({ value: marks });
  const [opacity, rest] = [numberOf(scope, spec.opacity, 10, 100), numberOf(scope, spec.rest, 0, 50)];
  const fade = numberOf(scope, spec.fade, 0, 200);
  return (look) => {
    const { value } = readMarks(look);
    return {
      style: style(look),
      ends: ends(look),
      smooth: smooth(look),
      space: space(look),
      line: line(look),
      from: from(look),
      coloring: coloring(look),
      marks: typeof value === "string" ? value : undefined,
      glow: glow(look),
      opacity: opacity(look),
      rest: rest(look),
      fade: fade(look),
    };
  };
}

/** How long a mark stays, in seconds. A switch stands for one second, and for none. */
function lingerOf(scope: Scope, given: Spectrum["linger"]): (look: Look) => number | undefined {
  const number = numberOf(scope, given, 0, 10);
  if (typeof given !== "string") return number;
  const read = scope.raw(given);
  return (look) => {
    const { value } = read(look);
    return typeof value === "boolean" ? Number(value) : number(look);
  };
}

/** The pitches that are written under it, in Hz, and where each is: it goes from 40 Hz to 16 kHz. */
const PITCHES = [50, 100, 200, 500, 1000, 2000, 5000, 10_000].map((hz) => ({
  text: hz < 1000 ? String(hz) : `${hz / 1000}k`,
  at: Math.log(hz / 40) / Math.log(16_000 / 40),
}));
/** What has its pitches from left to right. */
const ACROSS = new Set(["bars", "segments", "dots", "line", "mirror", "wave"]);

/** How the widget and the card have it, each time something that says so is another. */
function howOf(spec: Spectrum, scope: Scope): (look: Look) => How {
  const number = (given: number | string | undefined, low: number, high: number) => numberOf(scope, given, low, high);
  const [min, max, tilt] = [number(spec.min, QUIETEST, -10), number(spec.max, -40, LOUDEST), number(spec.tilt, 0, 6)];
  const [rise, fall, hold] = [number(spec.rise, 0, 2), number(spec.fall, 0, 5), lingerOf(scope, spec.linger)];
  const [bands, gain, boost] = [number(spec.bands, 0, 64), number(spec.gain, 0.1, 4), switchOf(scope, spec.boost)];
  const own = lookOf(spec.look, scope);
  return (look) => {
    const [low, count, calm] = [min(look) ?? QUIETEST, bands(look), isCalm()];
    const high = Math.max(max(look) ?? LOUDEST, low + 6);
    return {
      shape: { low, high, tilt: tilt(look) ?? 0, isBoosted: boost(look), gain: gain(look) ?? 1 },
      rise: calm ? 0 : (rise(look) ?? 0),
      fall: calm ? 0 : (fall(look) ?? 0),
      hold: hold(look),
      drops: calm,
      count: Math.round(count ?? 0) || undefined,
      look: own(look),
    };
  };
}

/** Sound by pitch, up to 20 times a second, in the theme's own style. */
export function SpectrumElement({ spec, scope }: { spec: Spectrum; scope: Scope }) {
  const [isAway, drawn] = [
    [useContext(Dark), useContext(Covered), useContext(Behind)].some(Boolean),
    useRef<Bars>(undefined),
  ];
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      if (!node) return undefined;
      const canvas = node.firstElementChild as HTMLCanvasElement;
      const [bars, read, how] = [new Bars(canvas), scope.raw(spec.spectrum), howOf(spec, scope)];
      const isScaled = switchOf(scope, spec.axis);
      drawn.current = bars;
      let worn: [Outfit | undefined, string] | undefined;
      const observer = new ResizeObserver(([{ contentRect }]) => bars.size(contentRect.width, contentRect.height));
      observer.observe(canvas);
      const stop = scope.add((look: Look) => {
        const [{ value, isOld }, outfit] = [read(look), scope.worn(look)];
        // A card or a tile with colours of its own says so on itself.
        look.own(TINTED);
        const tint = node.closest("[data-tint]")?.getAttribute("data-tint");
        const dress = `${node.closest(".card")?.getAttribute("data-dress")} ${tint}`;
        if (worn?.[0] !== outfit || worn?.[1] !== dress)
          bars.wear(outfit?.whole.elements.spectrum ?? {}, outfit?.whole.palette);
        worn = [outfit, dress];
        const now = how(look);
        bars.go(now);
        const style = now.look?.style ?? outfit?.whole.elements.spectrum?.style ?? "bars";
        const hasPitches = isScaled(look) && ACROSS.has(style) && fromOf(style, now.look?.from) !== "left";
        mark(node, "data-scaled", hasPitches ? "" : undefined);
        bars.show(value);
        mark(node, "data-old", isOld ? "" : undefined);
      });
      // Nothing is drawn while nobody can see it, so what it is by then is drawn when somebody can again.
      const seen = () => bars.draw();
      document.addEventListener("visibilitychange", seen);
      return () => {
        stop();
        bars.close();
        observer.disconnect();
        document.removeEventListener("visibilitychange", seen);
      };
    },
    [spec, scope, drawn],
  );
  // Another drawing has to be told as well.
  // biome-ignore lint/correctness/useExhaustiveDependencies: see above.
  useEffect(() => drawn.current?.away(isAway), [isAway, ref]);
  return (
    <div
      className="spectrum"
      data-part="spectrum"
      data-size={spec.look?.size}
      aria-hidden="true"
      {...common(spec)}
      ref={ref}
    >
      <canvas />
      {spec.axis !== undefined && (
        <div className="pitches" data-part="label">
          {PITCHES.map(({ text, at }) => (
            <span key={text} style={{ "--at": at.toFixed(3) } as CSSProperties}>
              {text}
            </span>
          ))}
        </div>
      )}
    </div>
  );
}
