import { useId } from "react";
import type { Trend } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import { above } from "../../theme/blink";
import { gradientNode, isGradient } from "../../theme/gradient";
import { wobbly } from "../../theme/shape";
import type { Outfit } from "../../theme/wardrobe";
import { format, joined } from "../../values/format";
import type { Point } from "../../values/past";
import type { Look } from "../../values/readers";
import { about, type Scale } from "../../values/reading";
import { mark, say } from "../../write";
import { common, givenRole } from "../common";
import { isCalm, switchOf } from "../sound/given";
import { Line } from "../text/text";
import { ahead, BEHIND, BEYOND, LASTS, slide, slides, stand } from "./glide";
import { type Ground, Rescale } from "./rescale";
import { curve, heights, places, type Spot } from "./smooth";

/** What the lines are drawn in. The browser stretches it to the size the graph has, so another size draws nothing again. */
const [WIDTH, HEIGHT] = [1000, 100];
const DRAWING = { viewBox: `0 0 ${WIDTH} ${HEIGHT}`, preserveAspectRatio: "none" } as const;
/** How many columns there are in a graph that is made of columns. */
const COLUMNS = 48;
export const COLUMNED = new Set(["bars", "dots", "segments"]);
/** What can be smooth: curves, or steps that slide. */
const SMOOTH = new Set(["area", "line", "steps"]);

interface Drawn {
  points: Point[];
  from: number;
  to: number;
  /** The points are one value that is a list of readings, and not what was kept of a value. */
  isList?: boolean;
}

/** The ends of the scale: what the value says, or round numbers about what was read and the level lines `at`. */
export function scaleOf({ ends, how }: Pick<Shown, "ends" | "how">, drawn: Drawn[], at: number[] = []): Scale {
  let [least, most] = [Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY];
  const reach = (value: number) => {
    [least, most] = [Math.min(least, value), Math.max(most, value)];
  };
  for (const { points } of drawn) for (const [, value] of points) if (value !== null) reach(value);
  for (const value of at) if (Number.isFinite(value)) reach(value);
  const isEmpty = least > most;
  if (how.min === "auto" && how.card.min === undefined && !isEmpty) {
    const room = (most - least || 1) * 0.15;
    return { low: least - room, high: ends.high ?? most + room };
  }
  const { low, high } = isEmpty ? about(0, 0) : about(least, most);
  // A level line above where the value ends is still to be seen.
  const above = Math.max(...at.filter(Number.isFinite), Number.NEGATIVE_INFINITY);
  return { low: ends.low ?? low, high: ends.high === undefined ? high : Math.max(ends.high, above) };
}

/** Where a reading stands in the drawing. With a `half` it grows from the middle, up or down. */
export function placing({ from, to }: Drawn, { low, high }: Scale, isLog: boolean, half?: "up" | "down") {
  const on = (value: number) => (isLog ? Math.sign(value) * Math.log10(Math.abs(value) + 1) : value);
  const [bottom, top] = [on(low), on(high)];
  const foot = half ? HEIGHT / 2 : HEIGHT;
  const reach = half === "down" ? -foot : foot;
  const x = (at: number) => (((at - from) / (to - from)) * WIDTH).toFixed(1);
  const y = (value: number) => {
    const share = (on(value) - bottom) / (top - bottom || 1);
    return (foot - Math.min(Math.max(share, 0), 1) * reach).toFixed(2);
  };
  return { x, y, foot, ground: { foot, reach }, ends: { low: bottom, high: top } };
}
type Placing = ReturnType<typeof placing>;

/**
 * The columns of a graph that is made of those, each as high as the middle of its readings. A list with more readings than columns has the
 * highest of them, so that a short peak is still there.
 */
export function columns({ points, from, to, isList }: Drawn, { y, foot }: Placing): string {
  const all = Array.from({ length: COLUMNS }, () => ({ sum: 0, count: 0, most: Number.NEGATIVE_INFINITY }));
  const isPeak = isList && points.length > COLUMNS;
  for (const [at, value] of points) {
    const column = all[Math.min(Math.max(Math.floor(((at - from) / (to - from)) * COLUMNS), 0), COLUMNS - 1)];
    if (value === null) continue;
    column.sum += value;
    column.count++;
    column.most = Math.max(column.most, value);
  }
  // Between two readings that are further apart than a column is wide, the one before holds.
  let last: string | undefined;
  return all
    .map(({ sum, count, most }, i) => {
      if (count > 0) last = y(isPeak ? most : sum / count);
      return last === undefined ? "" : `M${(((i + 0.5) / COLUMNS) * WIDTH).toFixed(1)} ${foot}V${last}`;
    })
    .join("");
}

/** A line that wavers as one drawn by hand does: only some of its points, and those not quite in their places. */
function byHand(drawn: Drawn, { x, y }: Placing): string {
  const next = wobbly(7);
  const points = drawn.points.filter((_, i) => i % 3 === 0 || i === drawn.points.length - 1);
  let isOn = false;
  return points
    .map(([at, value]) => {
      const before = isOn ? "L" : "M";
      isOn = value !== null;
      return value === null ? "" : `${before}${x(at)} ${(Number(y(value)) + next() * 1.5).toFixed(2)}`;
    })
    .join("");
}

/** The line through the points as path data, and the same closed along where it grows from. A gap in the readings is a gap in the line. */
function lines({ points, to }: Drawn, { x, y, foot }: Placing, isStepped: boolean): [line: string, area: string] {
  let [line, area] = ["", ""];
  let first: string | undefined;
  points.forEach(([at, value], i) => {
    if (value === null) return;
    const here = `${x(at)} ${y(value)}`;
    const step = isStepped ? `H${x(at)}V${y(value)}` : `L${here}`;
    line += first === undefined ? `M${here}` : step;
    area += first === undefined ? `M${x(at)} ${foot}L${here}` : step;
    first ??= x(at);
    // The last one holds until now, and one before a gap until that begins.
    const next = points[i + 1];
    if (next && next[1] !== null) return;
    const end = x(next ? next[0] : to);
    line += `L${end} ${y(value)}`;
    area += `L${end} ${y(value)}L${end} ${foot}Z`;
    first = undefined;
  });
  return [line, area];
}

/** The same as curves, and where the last of them goes. `end` is how long the last reading holds. */
function curves(drawn: Drawn, { x, y, foot }: Placing, end: number): [line: string, area: string, last: Spot[]] {
  const runs: Point[][] = [[]];
  drawn.points.forEach(([at, value], i) => {
    const before = drawn.points[i - 1];
    // One before a gap holds until that begins.
    if (value !== null) runs.at(-1)?.push([at, value]);
    else if (before && before[1] !== null) runs.push([]);
  });
  const isOn = typeof drawn.points.at(-1)?.[1] === "number";
  const ends = drawn.points.flatMap(([at, value], i) =>
    value === null && drawn.points[i - 1]?.[1] != null ? [at] : [],
  );
  let [line, area] = ["", ""];
  let last: Spot[] = [];
  runs.forEach((run, i) => {
    const value = run.at(-1)?.[1];
    if (typeof value !== "number") return;
    last = places(
      run,
      drawn,
      (at) => Number(x(at)),
      (one) => Number(y(one)),
    );
    const stop = Number(x(i < ends.length ? ends[i] : Math.max(drawn.to, run.at(-1)?.[0] ?? 0)));
    // The first place is in the middle of its readings, and the line begins where those do.
    const [begins, high] = [Number(x(run[0][0])), last[0][1]];
    if (last[0][0] > begins) last.unshift([begins, high]);
    last = [...last.filter(([at]) => at < stop - 0.5), [stop, Number(y(value))]];
    const all = curve(last);
    line += all;
    area += `M${last[0][0].toFixed(1)} ${foot}L${all.slice(1)}`;
    if (isOn && i === runs.length - 1) {
      // Until it is drawn again nobody knows how it goes on.
      const on = x(end);
      line += `H${on}`;
      area += `H${on}V${foot}Z`;
    } else area += `V${foot}Z`;
  });
  return [line, area, isOn ? last : []];
}

/** So many readings at the end are enough to know where the line comes to the edge. */
const LAST = 12;
/** The line in steps as data, and where it goes at its end. */
function stairs(drawn: Drawn, at: Placing, end: number): [line: string, area: string, last: Spot[]] {
  const [line, area] = lines({ ...drawn, to: end }, at, true);
  const spots: Spot[] = [];
  for (const [when, value] of drawn.points.slice(-LAST)) {
    if (value === null) spots.length = 0;
    else {
      const [x, y] = [Number(at.x(when)), Number(at.y(value))];
      spots.push([x, spots.at(-1)?.[1] ?? y], [x, y]);
    }
  }
  const high = spots.at(-1)?.[1];
  return [line, area, high === undefined ? [] : [...spots, [Number(at.x(end)), high]]];
}

/** Whether lines are smooth: as the card says, or else the display or the theme. */
export const isSmooth = (scope: Scope, look: Look, node: Element): boolean =>
  scope.look(look)?.smooth ??
  (scope.worn(look)?.whole.elements.trend?.smooth === true || above(node, ".stage")?.matches("[data-smooth]") === true);

/** Whether it also moves smoothly. What the user chose for this display or card counts for more than movement that is off in Windows. */
export const goesSmoothly = (scope: Scope, look: Look, node: Element): boolean =>
  isSmooth(scope, look, node) &&
  (!isCalm() || (scope.look(look)?.smooth ?? above(node, ".stage")?.matches("[data-smooth]") === true));

/** The light round a line is the same line again, wider and weaker each time, so it costs no filter and has the colour of the line. */
const LIGHTS = [3, 2, 1];
/** Lays light round a line in its drawing, or takes it away. `line`: where it goes now. */
export function shine(lines: Element, line: Element, isLit: boolean) {
  const lights = [...lines.querySelectorAll<SVGPathElement>(":scope > .light")];
  if (!isLit) {
    for (const light of lights) light.remove();
    return;
  }
  const d = line.getAttribute("d") ?? "";
  const all = lights.length
    ? lights
    : LIGHTS.map((far) => {
        const light = document.createElementNS("http://www.w3.org/2000/svg", "path");
        light.setAttribute("class", "light");
        light.style.setProperty("--far", String(far));
        line.before(light);
        return light;
      });
  for (const light of all) mark(light, "d", d);
}

/** Whether the lines have light round them: as the card says, or else the theme. */
export const isLit = (scope: Scope, look: Look): boolean =>
  (scope.look(look)?.graphGlow ?? scope.worn(look)?.whole.elements.trend?.glow ?? "none") !== "none";

/** Where the line is now. */
const leadOf = ({ points, to }: Drawn, { x, y }: Placing) => {
  const last = points.at(-1)?.[1];
  return typeof last === "number" ? `M${x(to)} ${y(last)}h0` : "";
};

/** The three places of the scale that are named: the highest, the middle and the lowest. In a mirrored one the lowest is in the middle. */
export function axis(
  nodes: Element[],
  { low, high }: Scale,
  { how: { way } }: Pick<Shown, "how">,
  scope: Scope,
  isMirrored = false,
) {
  const places = isMirrored ? [high, low, high] : [high, (low + high) / 2, low];
  const named = (decimals = way.decimals) =>
    places.map((at) => joined(format(at, { ...way, decimals }, scope.units, 0)));
  // On a small scale whole numbers can be the same one three times.
  const all = [undefined, 1, 2].map((decimals) => named(decimals));
  const said = all.find((one) => new Set(one).size === new Set(places).size) ?? all[0];
  nodes.forEach((node, i) => {
    say(node, said[i]);
  });
}

const inked = new WeakMap<Element, Outfit | undefined>();
/** Has the gradient of this theme there for the line and what is under it, when it has one: see elementRules in sheet.ts. */
export function ink(svg: SVGElement, outfit: Outfit | undefined) {
  if (inked.has(svg) && inked.get(svg) === outfit) return;
  inked.set(svg, outfit);
  const color = outfit?.whole.elements.trend?.color;
  const made =
    outfit && isGradient(color)
      ? gradientNode(color, { width: WIDTH, height: HEIGHT }, "shape", outfit.whole.palette)
      : undefined;
  svg.querySelector("defs")?.replaceChildren(...(made ? [made.node] : []));
  // The marks at the ends are in a drawing of their own.
  const { style } = svg.closest(".plot") as HTMLElement;
  if (made) style.setProperty("--inked", made.url);
  else style.removeProperty("--inked");
}

export function TrendElement({ spec, scope }: { spec: Trend; scope: Scope }) {
  const key = useId();
  const names = [spec.trend].flat();
  const start = (node: HTMLDivElement) => {
    const { minutes = 5 } = spec;
    const span = typeof minutes === "number" ? undefined : scope.value(minutes);
    const minutesOf = (look: Look) => (span ? Number(span(look).value) || 5 : Number(minutes));
    const reads = names.map((name, i) => scope.past(name, spec, minutesOf, `${key} ${i}`));
    const readState = scope.states(spec.state);
    const mirrors = switchOf(scope, spec.mirror);
    const svg = node.querySelector(".moves") as SVGElement;
    const plot = svg.closest(".plot") as Element;
    const drawings = [...svg.querySelectorAll(".lines")];
    const marks = [...node.querySelectorAll(".leads")];
    const levels = [...node.querySelectorAll(".at")];
    const ats = (spec.lines ?? []).map(({ at }) => (typeof at === "string" ? scope.raw(at) : () => ({ value: at })));
    const places = [...node.querySelectorAll(".axis > span")];
    const rescale = new Rescale();
    return (look: Look) => {
      const [all, given] = [reads.map((read) => read(look)), readState(look)];
      const outfit = scope.worn(look);
      const { style: theirs = "area", lead = "none" } = outfit?.whole.elements.trend ?? {};
      const style = scope.look(look)?.graph ?? theirs;
      ink(svg, outfit);
      const first = all[0].now;
      const levelsNow = ats.map((read) => Number(read(look).value ?? Number.NaN) * first.how.times);
      const scale = scaleOf(first, all, levelsNow);
      const isMirrored = all.length > 1 && mirrors(look);
      const isSmoothed = SMOOTH.has(style) && isSmooth(scope, look, node);
      const isStepped = style === "steps";
      const glows = isLit(scope, look);
      const time = all[0].to - all[0].from;
      const isSliding =
        isSmoothed && goesSmoothly(scope, look, node) && !all.some(({ isList }) => isList) && slides(plot, time);
      const behind = isSliding ? BEHIND : 0;
      const placed = (i: number) => {
        const shown = { ...all[i], from: all[i].from - behind, to: all[i].to - behind };
        return placing(shown, scale, spec.scale === "log", isMirrored ? (i === 0 ? "up" : "down") : undefined);
      };
      const { ground, ends } = placed(0);
      const grounds = drawings.map((one, i): [Element, Ground] => [one, placed(i).ground]);
      rescale.to(ends, isSliding, plot, [...grounds, ...levels.map((one): [Element, Ground] => [one, ground])]);
      const leads = all.flatMap((one, i) => {
        const at = placed(i);
        const [below, line] = [drawings[i].firstElementChild, drawings[i].lastElementChild] as [Element, Element];
        const group = marks[i].children[0];
        const end = group.children[0];
        const isColumned = COLUMNED.has(style);
        const role = givenRole(given) ?? one.now.role;
        if (i === 0 && !spec.roles) for (const of of [drawings[i], group]) mark(of, "data-role", role);
        const hasLead = lead !== "none" && !isColumned;
        if (isSmoothed) {
          const until = one.to + (isSliding ? BEYOND : 0);
          const [over, under, last] = isStepped ? stairs(one, at, until) : curves(one, at, until);
          mark(line, "d", over);
          mark(below, "d", under);
          shine(drawings[i], line, glows);
          // One that stands still ends at its last reading, and a step is at two heights there.
          const ends = isSliding
            ? heights(
                last,
                ahead(time).map((part) => WIDTH * (1 + part)),
              )
            : last.slice(-1).map(([, y]) => y);
          const plain = hasLead ? ends : [];
          const highs = plain.map((high, k) => rescale.at(high, (k * LASTS) / (plain.length - 1 || 1), grounds[i][1]));
          mark(end, "d", highs.length > 0 ? `M${WIDTH} ${highs[0].toFixed(2)}h0` : undefined);
          return highs.length > 0 ? [{ node: marks[i], by: highs.map((high) => high - highs[0]) }] : [];
        }
        const [over, under] = isColumned ? [columns(one, at), ""] : lines(one, at, style === "steps");
        mark(line, "d", style === "hand" ? byHand(one, at) : over);
        mark(below, "d", under);
        shine(drawings[i], line, glows && !isColumned);
        mark(end, "d", hasLead ? leadOf(one, at) : undefined);
        return [];
      });
      mark(plot, "data-slides", isSliding ? "" : undefined);
      if (isSliding) slide(plot, svg, time, leads);
      else stand(plot);
      const { y } = placed(0);
      // One on the very bottom says nothing, and a setting can so be none.
      levelsNow.forEach((at, i) => {
        mark(levels[i], "d", at > scale.low && at <= scale.high ? `M0 ${y(at)}H${WIDTH}` : undefined);
      });
      mark(node, "data-old", first.isOld ? "" : undefined);
      // With roles those decide the colours: an alarm that nothing on the graph shows would not be one.
      scope.means(node, first.state, ...(spec.roles ? [] : given));
      axis(places, scale, first, scope, isMirrored);
    };
  };
  const roleOf = (i: number) => spec.roles?.[i] ?? (i > 0 ? `series-${i + 1}` : undefined);
  return (
    <div className="trend" data-part="trend" {...common(spec)} ref={scope.write(start)}>
      <div className="graph">
        {spec.axis && (
          <div className="axis" data-part="label">
            <span />
            <span />
            <span />
          </div>
        )}
        <div className="plot">
          <svg {...DRAWING} aria-hidden="true">
            <path className="grid" d={`M0 0H${WIDTH}M0 ${HEIGHT / 2}H${WIDTH}M0 ${HEIGHT}H${WIDTH}`} />
            {spec.lines?.map(({ at, role = "dim" }) => (
              <path key={at} className="at" data-role={role} />
            ))}
          </svg>
          <div className="window">
            <svg className="moves" {...DRAWING} aria-hidden="true">
              <defs />
              {names.map((name, i) => (
                <g key={name} className="lines" data-role={roleOf(i)}>
                  <path className="area" />
                  <path className="line" />
                </g>
              ))}
            </svg>
          </div>
          {names.map((name, i) => (
            <svg key={name} className="leads" {...DRAWING} aria-hidden="true">
              <g className="lines" data-role={roleOf(i)}>
                <path className="lead" />
              </g>
            </svg>
          ))}
        </div>
      </div>
      {(spec.axis || spec.names) && (
        <div className="foot">
          {spec.axis && <Line part="label" template={`${ago(spec.minutes)} min ago`} size="XS" scope={scope} />}
          {spec.names?.map((name, i) => (
            <span key={name} className="named" data-role={roleOf(i) ?? "lit"}>
              <Line part="label" template={name} size="XS" scope={scope} />
            </span>
          ))}
          {spec.axis && <Line part="label" template="Now" size="XS" scope={scope} />}
        </div>
      )}
    </div>
  );
}

const ago = (minutes: Trend["minutes"] = 5) => (typeof minutes === "number" ? minutes : `{${minutes}}`);
