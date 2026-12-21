import { useId } from "react";
import type { Trend } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import { format, joined } from "../../values/format";
import type { Point } from "../../values/past";
import type { Look } from "../../values/readers";
import { about, type Scale } from "../../values/reading";
import { mark, say } from "../../write";
import { common } from "../common";
import { Line } from "../text/text";

/** What the lines are drawn in. The browser stretches it to the size the graph has, so another size draws nothing again. */
const [WIDTH, HEIGHT] = [1000, 100];

interface Drawn {
  points: Point[];
  from: number;
  to: number;
}

/** The ends of the scale: what the value says, or round numbers about what was read. */
function scaleOf({ ends, how }: Shown, drawn: Drawn[]): Scale {
  let [least, most] = [Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY];
  for (const { points } of drawn)
    for (const [, value] of points) if (value !== null) [least, most] = [Math.min(least, value), Math.max(most, value)];
  const isEmpty = least > most;
  if (how.min === "auto" && how.card.min === undefined && !isEmpty) {
    const room = (most - least || 1) * 0.15;
    return { low: least - room, high: ends.high ?? most + room };
  }
  const { low, high } = isEmpty ? about(0, 0) : about(least, most);
  return { low: ends.low ?? low, high: ends.high ?? high };
}

/** The line through the points as path data, and the same closed along the bottom. A gap in the readings is a gap in the line. */
function lines({ points, from, to }: Drawn, { low, high }: Scale, isLog: boolean): [line: string, area: string] {
  const on = (value: number) => (isLog ? Math.sign(value) * Math.log10(Math.abs(value) + 1) : value);
  const [bottom, top] = [on(low), on(high)];
  const x = (at: number) => (((at - from) / (to - from)) * WIDTH).toFixed(1);
  const y = (value: number) => {
    const share = (on(value) - bottom) / (top - bottom || 1);
    return ((1 - Math.min(Math.max(share, 0), 1)) * HEIGHT).toFixed(2);
  };
  let [line, area] = ["", ""];
  let first: string | undefined;
  points.forEach(([at, value], i) => {
    if (value === null) return;
    const here = `${x(at)} ${y(value)}`;
    line += `${first === undefined ? "M" : "L"}${here}`;
    area += first === undefined ? `M${x(at)} ${HEIGHT}L${here}` : `L${here}`;
    first ??= x(at);
    // The last one holds until now, and one before a gap until that begins.
    const next = points[i + 1];
    if (next && next[1] !== null) return;
    const end = x(next ? next[0] : to);
    line += `L${end} ${y(value)}`;
    area += `L${end} ${y(value)}L${end} ${HEIGHT}Z`;
    first = undefined;
  });
  return [line, area];
}

/** The three places of the scale that are named: the highest, the middle and the lowest. */
function axis(nodes: Element[], { low, high }: Scale, { how: { way } }: Shown, scope: Scope) {
  const named = (decimals = way.decimals) =>
    [high, (low + high) / 2, low].map((at) => joined(format(at, { ...way, decimals }, scope.units, 0)));
  // On a small scale whole numbers can be the same one three times.
  const all = [undefined, 1, 2].map((decimals) => named(decimals));
  const said = all.find((one) => new Set(one).size === 3) ?? all[0];
  nodes.forEach((node, i) => {
    say(node, said[i]);
  });
}

export function TrendElement({ spec, scope }: { spec: Trend; scope: Scope }) {
  const key = useId();
  const names = [spec.trend].flat();
  const start = (node: HTMLDivElement) => {
    const { minutes = 5 } = spec;
    const span = typeof minutes === "number" ? undefined : scope.value(minutes);
    const minutesOf = (look: Look) => (span ? Number(span(look).value) || 5 : Number(minutes));
    const reads = names.map((name, i) => scope.past(name, spec, minutesOf, `${key} ${i}`));
    const drawings = [...node.querySelectorAll(".lines")];
    const places = [...node.querySelectorAll(".axis > span")];
    return (look: Look) => {
      const all = reads.map((read) => read(look));
      const first = all[0].now;
      const scale = scaleOf(first, all);
      all.forEach((one, i) => {
        const [line, area] = lines(one, scale, spec.scale === "log");
        const [below, above] = drawings[i].children;
        mark(above, "d", line);
        mark(below, "d", area);
        if (i === 0 && !spec.roles) mark(drawings[i], "data-role", one.now.role);
      });
      mark(node, "data-old", first.isOld ? "" : undefined);
      scope.means(node, first.state);
      axis(places, scale, first, scope);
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
          <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
            {names.map((name, i) => (
              <g key={name} className="lines" data-role={roleOf(i)}>
                <path className="area" />
                <path className="line" />
              </g>
            ))}
          </svg>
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
