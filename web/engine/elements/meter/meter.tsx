import type { Meter } from "../../../formats/types";
import { own } from "../../own";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, say } from "../../write";
import { common } from "../common";
import { Drawing, Follower, type Moves, soonest } from "../sound/follow";
import { isCalm, numberOf, switchOf, wordOf } from "../sound/given";

/** The dB that a meter goes over: its 0 and its 100 are these. */
const [QUIETEST, LOUDEST] = [-60, 0];

const RESPONSES: Record<"instant" | "quick" | "smooth", Omit<Moves, "hold">> = {
  instant: { rise: 0, fall: 0 },
  quick: { rise: 0.015, fall: 0.35 },
  smooth: { rise: 0.3, fall: 0.3 },
};
const WORDS = Object.keys(RESPONSES) as (keyof typeof RESPONSES)[];
const CURVES = ["even", "console"] as const;
/** Where 0 dB is with the curve of a console, when its scale goes on over that. */
const UNITY = 0.75;
/** So many ms are between two drawings at least: readings come every 50, and what is between them needs no more. */
const LEAST = 26;

/** How loud each side is, from 0 to 1. A meter with one number has the same on both. */
function sides(value: unknown): [left: number, right: number] {
  const { left, right } =
    value !== null && typeof value === "object" ? (value as Record<string, unknown>) : { left: value };
  const loud = (one: unknown) => (typeof one === "number" ? Math.min(Math.max(one / 100, 0), 1) : 0);
  return [loud(left), loud(right ?? left)];
}

/** How far apart its numbers can be, in dB. */
const STEPS = [3, 6, 10, 20, 30];
/** At most so many steps, so that its numbers have room beside each other. */
const MOST_STEPS = 4;

interface Scale {
  low: number;
  high: number;
  curve?: (typeof CURVES)[number];
}
/** Less than this share of it between two numbers is too near. */
const NEAREST = 0.2;

/** The numbers beside it, from the loudest down. With the curve of a console the quiet ones would stand on each other. */
function numbersOf(scale: Scale): number[] {
  const { low, high } = scale;
  const step = STEPS.find((one) => (high - low) / one <= MOST_STEPS) ?? 30;
  const first = Math.floor(high / step) * step;
  const all = Array.from({ length: Math.floor((first - low) / step) + 1 }, (_, i) => first - i * step);
  let last = Number.POSITIVE_INFINITY;
  return all.filter((db) => {
    const at = shareOf(db, scale);
    if (last - at < NEAREST) return false;
    last = at;
    return true;
  });
}

/** Its colours, from the quiet end up, and in which it is there. */
const ROLES = ["lit", "warning", "danger"] as const;

/** What a widget and its card say of the scale. */
function scaling(spec: Meter, scope: Scope) {
  const change = own(scope.card.values, spec.meter);
  const levels = typeof change?.levels === "object" ? change.levels : spec.levels;
  const [low, high] = [
    numberOf(scope, change?.min ?? spec.min, QUIETEST, -10),
    numberOf(scope, change?.max ?? spec.max, -30, 6),
  ];
  const [warning, danger] = [levels?.warning, levels?.danger].map((one) => numberOf(scope, one, QUIETEST, LOUDEST));
  const curve = wordOf(scope, spec.curve, CURVES);
  return (look: Look) => {
    const from = low(look) ?? QUIETEST;
    const scale: Scale = { low: from, high: Math.max(high(look) ?? LOUDEST, from + 6), curve: curve(look) };
    return { scale, levels: { warning: warning(look), danger: danger(look) } };
  };
}

/** How much of a scale is under this many dB, from 0 to 1. */
function shareOf(db: number, { low, high, curve }: Scale): number {
  const even = (from: number, to: number) => Math.min(Math.max((db - from) / (to - from), 0), 1);
  if (curve !== "console") return even(low, high);
  const top = Math.min(0, high);
  if (db > top && high > 0) return UNITY + even(0, high) * (1 - UNITY);
  return (1 - Math.sqrt(1 - even(low, top))) * (high > 0 ? UNITY : 1);
}

/** Two bars that move up to 20 times a second. They are only moved: the page is not laid out for it, and React has no part in it. */
export function MeterElement({ spec, scope }: { spec: Meter; scope: Scope }) {
  const { upright } = spec;
  const hasLevels = spec.levels !== undefined || typeof own(scope.card.values, spec.meter)?.levels === "object";
  const roles = hasLevels ? ROLES : ROLES.slice(0, 1);
  const start = (node: HTMLDivElement) => {
    const bars = [...node.querySelectorAll(':scope > [data-part="bar"]')].map((bar) => ({
      fills: [...bar.querySelectorAll<HTMLElement>('[data-part="bar-fill"]')],
      zones: [...bar.querySelectorAll<HTMLElement>(".zone")],
      held: bar.querySelector<HTMLElement>(".held"),
      now: new Follower(true),
    }));
    const numbers = node.querySelector(".numbers");
    const [read, scaled] = [scope.raw(spec.meter), scaling(spec, scope)];
    const [response, hold] = [wordOf(scope, spec.response, WORDS), numberOf(scope, spec.linger, 0, 10)];
    const isScaled = switchOf(scope, spec.axis);
    let scale: Scale = { low: QUIETEST, high: LOUDEST };
    let ends: number[] = [];
    let moves: Moves = { ...RESPONSES.instant, hold: 0 };
    let shown = "";

    // What each part was moved to last: the browser writes it in a way of its own, so it can't be asked.
    const places = new Map<HTMLElement, string>();
    const move = (part: HTMLElement, share: number) => {
      const off = `${((share - 1) * 100).toFixed(1)}%`;
      if (places.get(part) === off) return;
      places.set(part, off);
      part.style.setProperty("transform", upright ? `translateY(${off.replace("-", "")})` : `translateX(${off})`);
    };
    /** With a theme whose bars are uncovered the fill lies still: its colours are those of the whole meter. Else it is moved, which costs less. */
    let isRevealed = false;
    const fillTo = (fill: HTMLElement, share: number) => {
      if (!isRevealed) return move(fill, share);
      const rest = `${((1 - share) * 100).toFixed(1)}%`;
      if (places.get(fill) === rest) return;
      places.set(fill, rest);
      fill.style.setProperty("clip-path", upright ? `inset(${rest} 0 0)` : `inset(0 ${rest} 0 0)`);
    };
    /** Whether it is another way now: then it is drawn at once, for until then a fill has no end. */
    const reveal = (wanted: boolean) => {
      if (wanted === isRevealed) return false;
      isRevealed = wanted;
      for (const fill of bars.flatMap(({ fills }) => fills)) {
        places.delete(fill);
        fill.style.removeProperty(wanted ? "transform" : "clip-path");
      }
      return true;
    };
    /** Of the fill of a colour only its own part is seen, so it moves only there: before it is empty, and after it full. */
    const within = (share: number, i: number) => {
      if (share <= (ends[i - 1] ?? 0)) return 0;
      return share >= (ends[i] ?? 1) ? 1 : share;
    };
    /** A meter that is silent is empty, wherever its scale begins. */
    const placed = (level: number) => (level <= 0 ? 0 : shareOf(QUIETEST - level * QUIETEST, scale));
    const drawing = new Drawing(
      (now) =>
        soonest(
          bars.map(({ fills, held, now: level }) => {
            const next = level.step(now, moves);
            const [share, highest] = [placed(level.level), placed(level.mark)];
            fills.forEach((fill, i) => {
              fillTo(fill, hasLevels ? within(share, i) : share);
            });
            if (held) {
              mark(held, "data-none", moves.hold > 0 && highest > 0 ? undefined : "");
              mark(held, "data-role", ROLES[ends.filter((end) => highest >= end).length]);
              move(held, highest);
            }
            return next;
          }),
        ),
      LEAST,
    );

    /** Where each colour is, and the numbers beside it: only when the scale is another one. */
    const lay = (now: ReturnType<ReturnType<typeof scaling>>, hasNumbers: boolean) => {
      const said = JSON.stringify([now, hasNumbers]);
      if (said === shown) return;
      shown = said;
      scale = now.scale;
      const { warning, danger } = now.levels;
      const red = danger === undefined ? 1.01 : shareOf(danger, scale);
      ends = [Math.min(warning === undefined ? red : shareOf(warning, scale), red), red];
      const at = [0, ...ends.map((end) => Math.min(end, 1)), 1].map((end) => `${(end * 100).toFixed(1)}%`);
      const back = [...ends.map((end) => Math.max(1 - end, 0)), 0].map((end) => `${(end * 100).toFixed(1)}%`);
      for (const { zones } of bars)
        zones.forEach((zone, i) => {
          zone.style.setProperty(
            "clip-path",
            upright ? `inset(${back[i]} 0 ${at[i]} 0)` : `inset(0 ${back[i]} 0 ${at[i]})`,
          );
        });
      node.toggleAttribute("data-scaled", hasNumbers);
      const all = hasNumbers ? numbersOf(scale) : [];
      while (numbers && numbers.childElementCount < all.length) numbers.append(document.createElement("span"));
      [...(numbers?.children ?? [])].forEach((one, i) => {
        const db = all[i];
        (one as HTMLElement).hidden = db === undefined;
        if (db === undefined) return;
        say(one, String(db));
        (one as HTMLElement).style.setProperty("--at", shareOf(db, scale).toFixed(3));
      });
    };

    const stop = scope.add((look: Look) => {
      const { value, isOld } = read(look);
      lay(scaled(look), isScaled(look));
      const isOther = reveal(scope.worn(look)?.whole.elements.bar?.reveal === true);
      const calm = isCalm();
      moves = { ...RESPONSES[(!calm && response(look)) || "instant"], hold: hold(look) ?? 0, drops: calm };
      const now = performance.now();
      sides(value).forEach((loud, i) => {
        bars[i].now.tell(loud, now);
      });
      if (isOther) drawing.now();
      else drawing.wake();
      mark(node, "data-old", isOld ? "" : undefined);
    });
    return () => {
      stop();
      drawing.close();
    };
  };
  // Some themes draw what is amber by its colour, and others by what it means.
  const fill = (state?: string) => <div data-part="bar-fill" data-state={state} />;
  const side = () => (
    <div data-part="bar">
      {hasLevels
        ? roles.map((role) => (
            <div key={role} className="zone" data-role={role}>
              {fill(role === "lit" ? undefined : role)}
            </div>
          ))
        : fill()}
      {spec.linger !== undefined && <i className="held" data-none="" />}
    </div>
  );
  return (
    <div
      className="meter"
      {...common(spec)}
      data-upright={upright ? "" : undefined}
      ref={(node) => (node ? start(node) : undefined)}
    >
      {side()}
      {side()}
      {spec.axis !== undefined && <div className="numbers" data-part="label" />}
    </div>
  );
}
