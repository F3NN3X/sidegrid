import { useMemo } from "react";
import type { Chart } from "../../../formats/types";
import { drawIcon } from "../../icons/icon";
import type { Scope, Shown } from "../../scope";
import { format, UNKNOWN } from "../../values/format";
import { within } from "../../values/names";
import type { Look } from "../../values/readers";
import { about, type Scale } from "../../values/reading";
import { mark, say } from "../../write";
import { common } from "../common";
import { Drawn } from "../drawn";
import { Line } from "../text/text";
import { curve, type Spot } from "../trend/smooth";
import { axis, COLUMNED, ink, isLit, isSmooth, placing, scaleOf, shine } from "../trend/trend";

const [WIDTH, HEIGHT] = [1000, 100];
/** The most places along the time: the same as a list has rows. */
const MOST = 100;
/** How wide an icon needs its place to be, in px. */
const ROOM = 20;

interface Times {
  /** The places of the list in the order of their times, and those times. */
  order: number[];
  at: number[];
  from: number;
  to: number;
}

/** When each of them is, with room for half a step before the first and after the last. */
function timesOf(list: unknown[], field: string): Times {
  const all = list
    .map((item, i) => [within(item, field.split("."), "id"), i] as const)
    .filter((one): one is readonly [number, number] => Number.isFinite(one[0]))
    .sort((a, b) => a[0] - b[0])
    .slice(0, MOST);
  const at = all.map(([time]) => time);
  const [first, last] = [at[0] ?? 0, at.at(-1) ?? 0];
  const step = at.length > 1 ? (last - first) / (at.length - 1) : 3_600_000;
  return { order: all.map(([, i]) => i), at, from: first - step / 2, to: last + step / 2 };
}

/** A line through the values at their times. A value that is missing is a gap. */
function path(values: (number | null)[], { at }: Times, { x, y }: ReturnType<typeof placing>): string {
  let isOn = false;
  return values
    .map((value, i) => {
      const wasOn = isOn;
      isOn = value !== null;
      if (value === null) return "";
      return wasOn ? `L${x(at[i])} ${y(value)}` : `M${x(at[i])} ${y(value)}h0`;
    })
    .join("");
}

/** The same as a curve. */
function curved(values: (number | null)[], { at }: Times, { x, y }: ReturnType<typeof placing>): string {
  const runs: Spot[][] = [[]];
  values.forEach((value, i) => {
    if (value === null) runs.push([]);
    else runs.at(-1)?.push([Number(x(at[i])), Number(y(value))]);
  });
  return runs.map((run) => (run.length === 0 ? "" : `${curve(run)}h0`)).join("");
}

/** Columns or shading: a rectangle about each place, from its height down to the bottom. */
function rects(tops: (number | undefined)[], { at, from, to }: Times, share: number): string {
  const wide = (WIDTH / Math.max(at.length, 1)) * share;
  return tops
    .map((top, i) => {
      if (top === undefined) return "";
      const x = ((at[i] - from) / (to - from)) * WIDTH - wide / 2;
      return `M${x.toFixed(1)} ${HEIGHT}V${top.toFixed(2)}h${wide.toFixed(1)}V${HEIGHT}Z`;
    })
    .join("");
}

const worn = new WeakMap<Element, Drawn>();

/** An icon for each place, as many as there is room for: the theme's picture of a kind of weather, or an icon of that name. */
function icons(row: HTMLElement, names: unknown[], times: Times, scope: Scope, look: Look) {
  const kit = scope.worn(look)?.kit;
  while (row.children.length > names.length) row.lastElementChild?.remove();
  while (row.children.length < names.length) {
    const place = document.createElement("span");
    const icon = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    icon.setAttribute("data-part", "icon");
    const art = Object.assign(document.createElement("span"), { className: "art" });
    place.append(art, icon);
    row.append(place);
  }
  const every = Math.max(Math.ceil((names.length * ROOM) / (row.clientWidth || names.length * ROOM)), 1);
  names.forEach((value, i) => {
    const place = row.children[i] as HTMLElement;
    const name = typeof value === "string" && i % every === 0 ? value : "";
    const left = ((times.at[i] - times.from) / (times.to - times.from)) * 100;
    place.style.setProperty("left", `${left.toFixed(2)}%`);
    const art = name ? kit?.art(name) : undefined;
    const picture = place.firstElementChild as HTMLElement;
    const drawn = worn.get(picture) ?? new Drawn(picture);
    worn.set(picture, drawn);
    drawn.wear(art);
    drawn.show(1, "normal");
    mark(picture, "data-none", art ? undefined : "");
    mark(place, "data-icon", art || !name ? undefined : name);
    drawIcon(place.lastElementChild as SVGSVGElement, art ? "" : name, art || !name ? undefined : kit?.icon(name));
  });
}

/** How a moment on the scale is said: by its day when the graph is longer than a day and a half. */
const moment = (at: number, { from, to }: Times, scope: Scope) =>
  format(at, { type: "time", format: to - from > 36 * 3_600_000 ? "day" : "clock" }, scope.units, at)[0];

/** A graph of a list with times: a line for each field, with columns, shading, icons and names where the widget says. */
export function ChartElement({ spec, scope }: { spec: Chart; scope: Scope }) {
  const { of, bars, shade, roles } = spec;
  const roleOf = (i: number) => roles?.[i] ?? (i > 0 ? `series-${i + 1}` : undefined);
  // biome-ignore lint/correctness/useExhaustiveDependencies: what it writes comes from these two alone.
  const ref = useMemo(() => {
    let redraw = () => {};
    const observer = new ResizeObserver(() => redraw());
    const start = (node: HTMLDivElement) => {
      const readList = scope.raw(spec.chart);
      const lines = of.map((field) => scope.column(spec.chart, field, spec));
      const columns = bars === undefined ? undefined : scope.column(spec.chart, bars);
      const svg = node.querySelector(".plot > svg") as SVGElement;
      const drawings = [...node.querySelectorAll(".lines")];
      const places = [...node.querySelectorAll(".axis > span")];
      const moments = [...node.querySelectorAll(".times > span")];
      const row = node.querySelector<HTMLElement>(".icons");
      const [shaded, columned] = [node.querySelector(".shade"), node.querySelector(".bars")];
      let again: Look | undefined;
      let named: unknown[] = [];
      let when = timesOf([], spec.at);
      // Another width has room for another number of icons.
      if (row) observer.observe(row);
      redraw = () => again && row && icons(row, named, when, scope, again);
      return (look: Look) => {
        const { value, isOld } = readList(look);
        ink(svg, scope.worn(look));
        const list = Array.isArray(value) ? value : [];
        when = timesOf(list, spec.at);
        const all = lines.map((read) => read(look));
        const values = all.map((one) => when.order.map((i) => one.all[i]?.value)).map((one) => one.map(numberOr));
        const drawn = values.map((one) => ({
          points: one.map((value, i): [number, number | null] => [when.at[i], value]),
          from: when.from,
          to: when.to,
        }));
        const first: Pick<Shown, "how" | "ends"> = all[0];
        const columnsNow = columns?.(look);
        const heights = when.order.map((i) => numberOr(columnsNow?.all[i]?.value));
        // In the same unit as the lines they stand on their scale, and else on one of their own.
        const unit = columnsNow?.how.way.unit;
        const isShared = unit !== undefined && unit === first.how.way.unit;
        const beside = heights.map((value, i): [number, number | null] => [when.at[i], value]);
        // An end the line found for itself is raised for a taller bar; a fixed one stays.
        const { ends } = first;
        const isRaised = isShared && first.how.max === "auto" && ends.high !== undefined;
        const high = isRaised ? Math.max(ends.high ?? 0, ...heights.map((one) => one ?? 0)) : ends.high;
        const scale = scaleOf(
          { ...first, ends: { ...ends, high } },
          isShared ? [...drawn, { points: beside, from: when.from, to: when.to }] : drawn,
        );
        // What it means is what it means now, not at the far end of a forecast.
        const now = look.now();
        const near = when.at.reduce(
          (best, at, i) => (Math.abs(at - now) < Math.abs(when.at[best] - now) ? i : best),
          0,
        );
        const current = when.order[near] ?? 0;
        const draws = isSmooth(scope, look, node) ? curved : path;
        const glows = isLit(scope, look);
        values.forEach((one, i) => {
          const at = placing(drawn[i], scale, spec.scale === "log");
          const line = drawings[i].lastElementChild as Element;
          mark(line, "d", draws(one, when, at));
          shine(drawings[i], line, glows);
          if (i === 0 && !roles) mark(drawings[i], "data-role", all[0].all[current]?.role);
        });
        if (columnsNow && columned) {
          const top = columnsNow.ends.high ?? about(0, Math.max(...heights.map((one) => one ?? 0), 0)).high;
          const own: Scale = isShared ? scale : { low: 0, high: top };
          const { y } = placing(drawn[0], own, isShared && spec.scale === "log");
          mark(
            columned,
            "d",
            rects(
              heights.map((one) => (one === null ? undefined : Number(y(one)))),
              when,
              0.6,
            ),
          );
        }
        if (shade && shaded) {
          const on = when.order.map((i) => (within(list[i], shade.split("."), "id") ? 0 : undefined));
          mark(shaded, "d", rects(on, when, 1));
        }
        if (row) {
          const field = (spec.icons as string).split(".");
          named = when.order.map((i) => within(list[i], field, "id"));
          again = look;
          icons(row, named, when, scope, look);
        }
        if (places.length > 0) {
          if (when.at.length > 0) axis(places, scale, first, scope);
          else for (const place of places) say(place, "");
          const [from, last] = [when.at[0], when.at.at(-1)];
          // With two there is no middle one.
          const middle = when.at.length > 2 ? when.at[Math.floor(when.at.length / 2)] : undefined;
          [from, middle, last].forEach((at, i) => {
            say(moments[i], at === undefined || last === undefined ? "" : moment(at, when, scope));
          });
        }
        mark(node, "data-none", when.at.length === 0 ? "" : undefined);
        mark(node, "data-old", isOld ? "" : undefined);
        scope.means(node, ...all.map((one) => one.all[current]?.state));
        const style = scope.worn(look)?.whole.elements.trend?.style ?? "";
        mark(node, "data-columned", COLUMNED.has(style) ? "" : undefined);
      };
    };
    const write = scope.write(start);
    return (node: HTMLDivElement | null) => {
      const stop = write(node);
      return () => {
        stop?.();
        observer.disconnect();
      };
    };
  }, [spec, scope]);
  return (
    <div className="trend chart" data-part="trend" {...common(spec)} ref={ref}>
      {spec.names && (
        <div className="foot legend">
          {spec.names.map((name, i) => (
            <span key={name} className="named" data-role={roleOf(i) ?? "lit"}>
              <Line part="label" template={name} size="XS" scope={scope} />
            </span>
          ))}
        </div>
      )}
      {spec.icons && <div className="icons" />}
      <div className="graph">
        {spec.axis && (
          <div className="axis" data-part="label">
            <span />
            <span />
            <span />
          </div>
        )}
        <div className="plot">
          <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
            <defs />
            {shade && <path className="shade" />}
            <path className="grid" d={`M0 0H${WIDTH}M0 ${HEIGHT / 2}H${WIDTH}M0 ${HEIGHT}H${WIDTH}`} />
            {bars && <path className="bars" data-role={`series-${of.length + 1}`} />}
            {of.map((field, i) => (
              <g key={field} className="lines" data-role={roleOf(i)}>
                <path className="line" />
              </g>
            ))}
          </svg>
          <span className="none" data-part="label">
            {UNKNOWN}
          </span>
        </div>
      </div>
      {spec.axis && (
        <div className="foot times" data-part="label">
          <span />
          <span />
          <span />
        </div>
      )}
    </div>
  );
}

const numberOr = (value: unknown): number | null => (typeof value === "number" ? value : null);
