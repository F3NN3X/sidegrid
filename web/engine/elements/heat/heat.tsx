import { useMemo } from "react";
import type { Heat } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Reading } from "../../values/reading";
import { mark } from "../../write";
import { common } from "../common";
import { wordOf } from "../sound/given";
import { RAMPS } from "../spectrum/tones";

/** The most places there can be. */
const MOST = 400;
/** Between two places, in px, as heat.css has it. */
const GAP = 3;

/** The scales of several colours, each in as many steps as there are between two readings that look different. */
const STEPS = 48;
const scales = new Map<string, string[]>();
function scaleOf(name: keyof typeof RAMPS): string[] | undefined {
  const [had, stops] = [scales.get(name), RAMPS[name]];
  if (had || !stops) return had;
  const parts = stops.map((color) => [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16)));
  const made = Array.from({ length: STEPS + 1 }, (_, i) => {
    const at = (i / STEPS) * (parts.length - 1);
    const [from, to] = [parts[Math.floor(at)], parts[Math.ceil(at)]];
    return `rgb(${from.map((one, part) => Math.round(one + (to[part] - one) * (at % 1))).join(" ")})`;
  });
  scales.set(name, made);
  return made;
}
const NAMES = Object.keys(RAMPS) as (keyof typeof RAMPS)[];

/** How the places lie in the room there is: as many rows as asked for, or as many as make the places largest. */
function lay(node: HTMLElement, count: number, [width, height]: [number, number], { rows, square }: Heat) {
  if (count === 0 || width === 0 || height === 0) return;
  const down = rows ?? best(count, width, height);
  const across = Math.ceil(count / down);
  const size = (room: number, places: number) => Math.max((room - GAP * (places - 1)) / places, 1);
  const [wide, high] = [size(width, across), size(height, down)];
  const least = Math.min(wide, high);
  node.style.setProperty("--down", String(down));
  node.style.setProperty("--wide", `${(square ? least : wide).toFixed(2)}px`);
  node.style.setProperty("--high", `${(square ? least : high).toFixed(2)}px`);
}

/** The number of rows with the largest squares in it, and with the fewest empty places. */
function best(count: number, width: number, height: number): number {
  let [found, most] = [1, 0];
  for (let down = 1; down <= count; down++) {
    const across = Math.ceil(count / down);
    const size = Math.min(width / across, height / down) * (count / (across * down));
    if (size > most) [found, most] = [down, size];
  }
  return found;
}

/** A field of colour: each item of a list is a place, the stronger the more it has. */
export function HeatElement({ spec, scope }: { spec: Heat; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      if (!node) return undefined;
      let [count, room]: [number, [number, number]] = [0, [0, 0]];
      const read = scope.field(spec.heat, spec.of, spec);
      const rampOf = wordOf(scope, spec.ramp, NAMES);
      const observer = new ResizeObserver(([{ contentRect }]) => {
        room = [contentRect.width, contentRect.height];
        lay(node, count, room, spec);
      });
      observer.observe(node);
      const stop = scope.add((look) => {
        const all = read(look).slice(-MOST);
        const ramp = rampOf(look);
        fill(node, all, ramp && scaleOf(ramp));
        if (count !== all.length) lay(node, all.length, room, spec);
        count = all.length;
      });
      return () => {
        stop();
        observer.disconnect();
      };
    },
    [spec, scope],
  );
  return <div className="heat" data-part="heat" {...common(spec)} ref={ref} />;
}

function fill(node: HTMLElement, all: Reading[], scale: string[] | undefined) {
  mark(node, "data-ramp", scale ? "" : undefined);
  while (node.children.length > all.length) node.lastElementChild?.remove();
  while (node.children.length < all.length) node.append(document.createElement("i"));
  all.forEach(({ share, role }, i) => {
    const place = node.children[i] as HTMLElement;
    mark(place, "data-role", role);
    place.style.setProperty("--strength", share.toFixed(3));
    if (scale) place.style.setProperty("--ramped", scale[Math.round(Math.min(Math.max(share, 0), 1) * STEPS)]);
  });
}
