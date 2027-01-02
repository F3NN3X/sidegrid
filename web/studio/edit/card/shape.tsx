import { mostPad, takes } from "../../../engine/theme/look.ts";
import type { Card, CardLook, Widget } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { useWorn } from "../../draw/worn.ts";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { orNone, put } from "./changes.ts";
import { DIFFER, type DressProps } from "./dress.tsx";

const THEME = { value: "theme", title: "Theme default" };
const OWN = { value: "own", title: "Custom" };
const GRAPHS = [
  THEME,
  { value: "area", title: "Area chart" },
  { value: "line", title: "Line" },
  { value: "steps", title: "Steps" },
  { value: "bars", title: "Columns" },
  { value: "segments", title: "Segmented columns" },
  { value: "dots", title: "Dots" },
  { value: "hand", title: "Drawn by hand" },
];
const SMOOTH = [THEME, { value: "on", title: "On" }, { value: "off", title: "Off" }];
const BARS = [THEME, { value: "solid", title: "In one piece" }, { value: "cells", title: "Cells" }];
const GLOWS = [
  THEME,
  { value: "none", title: "None" },
  { value: "soft", title: "Soft" },
  { value: "strong", title: "Strong" },
];

/** What of a look is a number: how it is asked for, and what it begins with. */
interface Sized {
  label: string;
  /** The name of the slider, once it is there. */
  size: string;
  first: number;
  min?: number;
  max: number;
  step?: number;
  unit: string;
  /** So many of the slider are one in the file. */
  times?: number;
}
const SIZED = {
  ringThick: {
    label: "Ring thickness",
    size: "Ring width",
    first: 1,
    min: 30,
    max: 200,
    step: 5,
    unit: "%",
    times: 100,
  },
  thick: { label: "Bar thickness", size: "Thickness", first: 1, min: 30, max: 200, step: 5, unit: "%", times: 100 },
  corners: { label: "Corners", size: "Corner radius", first: 16, max: 60, unit: "px" },
  pad: { label: "Padding", size: "Spacing", first: 14, max: 48, unit: "px" },
  edge: { label: "Edge", size: "Width", first: 2, max: 12, unit: "px" },
  blur: { label: "Background blur", size: "Blur amount", first: 12, max: 24, unit: "px" },
} satisfies Record<string, Sized>;

/** The chart of a list, such as that of a forecast, has its own lines. */
const WITH: Record<"graph" | "lines" | "moves" | "rings" | "gauge" | "bar" | "thick" | "numberGlow", RegExp> = {
  graph: /"trend":/,
  lines: /"(trend|chart)":/,
  rings: /"rings":/,
  gauge: /"gauge":/,
  // A symbol can fill up as a bar does.
  moves: /"(chart|bar|gauge|rings)":|"symbol":[^{}]*"fill":/,
  bar: /"bar":/,
  thick: /"(bar|range)":/,
  // Large titles too, such as the time on a clock, also where a setting says how large it is.
  numberGlow: /"(number|gauge|stat)":|"style":"title"[^{}]*"size":"(X*L|\{)|"size":"(X*L|\{)[^{}]*"style":"title"/,
};
/** Whether the widget has something that this draws. Nobody knows it of a script, or of several cards at once. */
function draws(widget: Widget | undefined, what: keyof typeof WITH): boolean {
  if (!widget || widget.script) return true;
  return WITH[what].test(JSON.stringify([widget.view, widget.layouts, widget.details]));
}

interface Props extends DressProps {
  /** How large the card is, in px. Not of several at once. */
  box?: { width: number; height: number };
}

/** How the card is shaped, and how its graphs and bars are drawn. */
export function Shape({ edit, card, widget, setCard, box, differs = new Set() }: Props) {
  const look: CardLook = card.look ?? {};
  const { worn } = useWorn(edit.page.theme ?? edit.screen.theme, edit.drawn);
  const can = worn ? takes(worn.whole, card.surface) : { corners: true, edge: true };
  const isOther = (key: keyof CardLook) => differs.has(`look.${key}`);
  const set = <K extends keyof CardLook>(key: K, value: CardLook[K] | undefined, as?: string) =>
    setCard((now) => put(now, "look", orNone(put(now.look ?? {}, key, value)) as Card["look"]), { as });
  const about = (key: keyof CardLook) => ({
    hint: isOther(key) && DIFFER,
    onReset: look[key] === undefined && !isOther(key) ? undefined : () => set(key, undefined),
  });
  const words = (key: "graph" | "graphGlow" | "bar" | "glow" | "numberGlow", label: string, options: typeof GRAPHS) => (
    <Line label={label} isWide {...about(key)}>
      <Choice
        options={options}
        value={isOther(key) ? "" : (look[key] ?? THEME.value)}
        onChange={({ target }) =>
          set(key, target.value === THEME.value ? undefined : (target.value as CardLook[typeof key]))
        }
      />
    </Line>
  );
  const sized = (key: keyof typeof SIZED, blocked?: string, note?: string) => {
    const { label, size, first, unit, times = 1, ...ends }: Sized = SIZED[key];
    const value = look[key];
    const options = key === "corners" ? [THEME, OWN, { value: "pill", title: "Fully rounded" }] : [THEME, OWN];
    const chosen = value === undefined ? THEME.value : value === "pill" ? value : OWN.value;
    const slide = (to: number) => set(key, to / times, `look ${key}`);
    const { hint, onReset } = about(key);
    return (
      <>
        <Line label={label} isWide hint={blocked ?? hint} onReset={onReset}>
          <Choice
            options={options}
            value={isOther(key) ? "" : chosen}
            disabled={blocked !== undefined}
            onChange={({ target }) =>
              set(key, target.value === THEME.value ? undefined : target.value === "pill" ? ("pill" as never) : first)
            }
          />
        </Line>
        {typeof value === "number" && blocked === undefined && (
          <Line label={size} hint={note}>
            <Slider value={Math.round(value * times)} unit={unit} {...ends} onDrag={slide} onValue={slide} />
          </Line>
        )}
      </>
    );
  };
  const most = box ? mostPad(Math.min(box.width, box.height)) : 0;
  const isStopped = box !== undefined && (look.pad ?? 0) > most;
  // The lines of a list are never in steps, by hand or columns.
  const isLine = !["bars", "dots", "segments", "hand"].includes(look.graph ?? "");
  const isSmoothed = draws(widget, "moves") || (draws(widget, "graph") && (isLine || look.smooth !== undefined));
  const isLined = draws(widget, "lines") && (isLine || look.graph === "hand" || look.graphGlow !== undefined);
  // Most themes draw their gauges themselves, and those stay as they are.
  const isDrawn = worn?.whole.files.drawings?.gauge !== undefined;
  const isRinged = draws(widget, "rings") || look.ringThick !== undefined || (draws(widget, "gauge") && !isDrawn);
  const others = [...differs].filter((one) => one.startsWith("look.")).length;
  return (
    <Fold id="card.shape" title="Shape and style" changed={Object.keys(look).length + others}>
      {draws(widget, "graph") && words("graph", "Graphs", GRAPHS)}
      {isSmoothed && (
        <Line label="Smooth movement" isWide {...about("smooth")}>
          <Choice
            options={SMOOTH}
            value={isOther("smooth") ? "" : look.smooth === undefined ? THEME.value : look.smooth ? "on" : "off"}
            onChange={({ target }) => set("smooth", target.value === THEME.value ? undefined : target.value === "on")}
          />
        </Line>
      )}
      {isLined && words("graphGlow", "Graph glow", GLOWS)}
      {isRinged && sized("ringThick")}
      {draws(widget, "bar") && words("bar", "Bars", BARS)}
      {draws(widget, "thick") && sized("thick")}
      {sized("corners", can.corners ? undefined : "Theme controls the corners.")}
      {sized("pad", undefined, isStopped ? `Maximum for this card · ${most} px.` : undefined)}
      {sized("edge", can.edge ? undefined : "This theme draws a frame instead.")}
      {sized(
        "blur",
        card.surface === "none" ? "A card without a surface has none." : undefined,
        "It is seen where the card is see-through.",
      )}
      {words("glow", "Card glow", GLOWS)}
      {draws(widget, "numberGlow") && words("numberGlow", "Number glow", GLOWS)}
    </Fold>
  );
}
