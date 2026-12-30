import { useContext, useEffect, useMemo, useRef } from "react";
import type { Meter } from "../../../formats/types";
import { own } from "../../own";
import type { Scope } from "../../scope";
import { Behind, Covered, Dark } from "../../seen";
import { tintedBy } from "../../theme/tint";
import type { Look } from "../../values/readers";
import { mark, say } from "../../write";
import { Segments } from "../bar/segments";
import { common } from "../common";
import { Drawing, Follower, type Moves, soonest } from "../sound/follow";
import { isCalm, numberOf, onCalm, switchOf, wordOf } from "../sound/given";
import { Drawn } from "./face";
import { asGradient, faceOf, lookOf, type OwnLook, stopsOf } from "./look";
import { DEEPEST, endsOf, LOUDEST, numbersOf, QUIETEST, type Scale, scaling, shareOf, sides, written } from "./scale";

const RESPONSES: Record<"instant" | "quick" | "smooth", Omit<Moves, "hold">> = {
  instant: { rise: 0, fall: 0 },
  quick: { rise: 0.015, fall: 0.35 },
  smooth: { rise: 0.3, fall: 0.3 },
};
const WORDS = Object.keys(RESPONSES) as (keyof typeof RESPONSES)[];
/** So many ms are between two drawings at least: readings come every 50, and what is between them needs no more. */
const LEAST = 26;
/** So many ms are between two numbers that are written, or nobody could read them. */
const READABLE = 200;
/** So many dB under the loudest are as loud as sound gets, and so many ms its light stays on. */
const [CLIPS, LIGHTS] = [0.12, 10_000];
/** What `wide` says for the width an upright one has by itself. */
const USUAL = 58;

/** Its colours, from the quiet end up, and in which it is there. */
const ROLES = ["lit", "warning", "danger"] as const;
const LETTERS = ["L", "R"] as const;

/** What a reader asks for that looks at whether the user wants less movement, to run again when that is another. */
const CALM = "calm";

/** What of it has to be told from outside: that nobody sees it, or that somebody does again. */
interface Going {
  away: (isAway: boolean) => void;
}

/** Bars that move up to 20 times a second. They are only moved: the page is not laid out for it, and React has no part in it. */
function begin(node: HTMLElement, spec: Meter, scope: Scope, hasLevels: boolean, going: { current?: Going }) {
  const upright = spec.upright === true;
  const bars = [...node.querySelectorAll<HTMLElement>('[data-part="bar"]')].map((bar) => ({
    fills: [...bar.querySelectorAll<HTMLElement>('[data-part="bar-fill"]')],
    zones: [...bar.querySelectorAll<HTMLElement>(".zone")],
    held: bar.querySelector<HTMLElement>(".held"),
    now: new Follower(true),
  }));
  const [first, numbers, canvas] = [
    node.querySelector('[data-part="bar"]') as HTMLElement,
    node.querySelector(".numbers"),
    node.querySelector("canvas"),
  ];
  const [lights, readings] = [[...node.querySelectorAll(".light")], [...node.querySelectorAll(".reading")]];
  const [read, scaled, looked] = [scope.raw(spec.meter), scaling(spec, scope), lookOf(spec.look, scope)];
  const [response, hold] = [wordOf(scope, spec.response, WORDS), numberOf(scope, spec.linger, 0, 10)];
  const [isScaled, wide] = [switchOf(scope, spec.axis), numberOf(scope, spec.wide, 8, 1000)];
  // In a row its share of the room is its width, and in a column its height.
  const share = node.parentElement?.classList.contains("row") ? spec.grow : undefined;
  let [timesHad, shareHad]: (number | undefined)[] = [];
  /** How much wider than usual it is: its own width, or its share of the row, which with numbers is never less than usual. */
  const widen = (look: Look) => {
    const times = (wide(look) ?? USUAL) / USUAL;
    const own = share && share * (isScaled(look) ? Math.max(times, 1) : times);
    if (times === timesHad && own === shareHad) return;
    mark(node, "data-times", times === 1 ? undefined : "");
    node.style.setProperty("--times", String(times));
    if (own) node.style.setProperty("flex-grow", String(own));
    if (timesHad !== undefined) scope.reshaped();
    [timesHad, shareHad] = [times, own];
  };
  const face = canvas ? new Drawn(canvas) : undefined;
  const segments = new Segments(node, first, upright, () => {
    lay();
    drawing.now();
  });
  let given: { now: ReturnType<ReturnType<typeof scaling>>; look: OwnLook; hasNumbers: boolean; wears: string };
  let [scale, ends, moves]: [Scale, [number, number], Moves] = [
    { low: QUIETEST, high: LOUDEST },
    [1.01, 1.01],
    { ...RESPONSES.instant, hold: 0 },
  ];
  let [shown, isFace, isToned] = ["", false, false];
  /** Until when the light of each side is on, and what is written of it, and since when. */
  const until: [number, number] = [0, 0];
  const said: [string, string] = ["", ""];
  let saidAt = 0;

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
    // Colours that lie along all of it are in the first one.
    if (!hasLevels || isToned) return share;
    if (share <= (ends[i - 1] ?? 0)) return 0;
    return share >= (ends[i] ?? 1) ? 1 : share;
  };
  /** The dB that nothing is heard at: only a scale that begins lower asks for more than usual. */
  let floor = QUIETEST;
  /** A meter that is silent is empty, wherever its scale begins. */
  const placed = (level: number) => (level <= 0 ? 0 : shareOf(floor - level * floor, scale));

  /** What is written of both sides: as it is now, or where it was loudest. Gives in how many ms it is written again. */
  const write = (now: number): number | undefined => {
    const texts = bars.map(({ now: one }) => written(moves.hold > 0 ? one.mark : one.level, floor));
    if (texts[0] === said[0] && texts[1] === said[1]) return undefined;
    if (now - saidAt < READABLE) return READABLE - (now - saidAt);
    saidAt = now;
    texts.forEach((text, i) => {
      said[i] = text;
      if (!isFace && readings[i]) say(readings[i], text);
    });
    return undefined;
  };

  const drawing = new Drawing((now) => {
    const nexts = bars.map(({ now: one }) => one.step(now, moves));
    const { look } = given;
    if (look.readings) nexts.push(write(now));
    const isLit: [boolean, boolean] = [now < until[0], now < until[1]];
    if (look.clip) for (const one of until) if (one > now) nexts.push(one - now);
    if (isFace && face) {
      const levels: [number, number] = [placed(bars[0].now.level), placed(bars[1].now.level)];
      const marks: [number, number] = [placed(bars[0].now.mark), placed(bars[1].now.mark)];
      const all = {
        levels,
        marks: moves.hold > 0 ? marks : undefined,
        said: look.readings ? said : undefined,
        clips: look.clip ? isLit : undefined,
      };
      const next = face.draw(now, all);
      // While nobody can see it nothing moves by itself: it goes on from the time it is then.
      return face.isAway ? undefined : soonest([...nexts, next]);
    }
    bars.forEach(({ fills, held, now: level }, i) => {
      const [share, highest] = [segments.snap(placed(level.level)), placed(level.mark)];
      fills.forEach((fill, i) => {
        fillTo(fill, within(share, i));
      });
      if (held) {
        mark(held, "data-none", moves.hold > 0 && highest > 0 ? undefined : "");
        mark(held, "data-role", ROLES[ends.filter((end) => highest >= end).length]);
        move(held, segments.snap(highest));
      }
      if (lights[i]) mark(lights[i], "data-lit", isLit[i] ? "" : undefined);
    });
    return soonest(nexts);
  }, LEAST);

  /** Where each colour is, and the numbers beside it: only when the scale is another one, or it is drawn in another way. */
  function lay() {
    const { now, look, hasNumbers, wears } = given;
    const calm = isCalm();
    const key = JSON.stringify([now, look, hasNumbers, wears, segments.count, calm]);
    if (key === shown) return;
    shown = key;
    scale = now.scale;
    const raw = endsOf(scale, now.levels);
    ends = segments.count > 0 ? [segments.snap(raw[0]), raw[1] > 1 ? raw[1] : segments.snap(raw[1])] : raw;
    const at = [0, ...ends.map((end) => Math.min(end, 1)), 1].map((end) => `${(end * 100).toFixed(1)}%`);
    const back = [...ends.map((end) => Math.max(1 - end, 0)), 0].map((end) => `${(end * 100).toFixed(1)}%`);
    for (const { zones } of bars)
      zones.forEach((zone, i) => {
        zone.style.setProperty(
          "clip-path",
          // Colours that lie along all of it are in the first one.
          isToned ? "none" : upright ? `inset(${back[i]} 0 ${at[i]} 0)` : `inset(0 ${back[i]} 0 ${at[i]})`,
        );
      });
    node.toggleAttribute("data-scaled", hasNumbers && !isFace);
    const all = hasNumbers ? numbersOf(scale) : [];
    while (numbers && numbers.childElementCount < all.length) numbers.append(document.createElement("span"));
    [...(numbers?.children ?? [])].forEach((one, i) => {
      const db = all[i];
      (one as HTMLElement).hidden = db === undefined;
      if (db === undefined) return;
      say(one, String(db));
      (one as HTMLElement).style.setProperty("--at", shareOf(db, scale).toFixed(3));
    });
    if (!spec.look) return;
    // What has no levels is in one colour, unless it is given others.
    const stops = stopsOf(look.coloring, raw);
    if (isToned) node.style.setProperty("--tone", asGradient(stops, upright));
    const style = faceOf(look);
    if (style && face)
      face.wear({
        face: style,
        stops,
        cells: look.cells,
        hasSides: look.sides,
        isUpright: upright,
        numbers: all.map((db) => ({ text: String(db), at: shareOf(db, scale) })),
        isCalm: calm,
      });
  }

  /** The drawing it has now, and all that depends on it. Gives whether its fills are moved in another way. */
  const dress = (look: Look): boolean => {
    const [own, outfit, palette] = [looked(look), scope.worn(look), scope.palette(look)];
    const had = node.getAttribute("data-style") ?? undefined;
    let wears = "";
    if (spec.look) {
      // A card or a tile with colours of its own says so on itself.
      const colors = tintedBy(node, look, palette ?? outfit?.whole.palette ?? {});
      wears = `${outfit?.id} ${node.closest(".card")?.getAttribute("data-dress")} ${colors.lit}`;
      isFace = faceOf(own) !== undefined;
      isToned = !isFace && own.coloring !== undefined;
      const isStyled = isFace || own.style === "segments";
      mark(node, "data-style", isStyled ? own.style : undefined);
      node.toggleAttribute("data-toned", isToned);
      node.toggleAttribute("data-sides", own.sides);
      node.toggleAttribute("data-readings", own.readings);
      node.toggleAttribute("data-clip", own.clip);
      const cells = own.style === "segments" ? outfit?.kit.cells() : undefined;
      segments.wear(cells, colors, own.cells);
      if (shown !== "" && had !== (isStyled ? own.style : undefined)) scope.reshaped();
    }
    given = { now: scaled(look), look: own, hasNumbers: isScaled(look), wears };
    return reveal(isToned || segments.count > 0 || outfit?.whole.elements.bar?.reveal === true);
  };

  const stop = scope.add((look: Look) => {
    look.own(CALM);
    const { value, isOld } = read(look);
    if (upright && spec.wide !== undefined) widen(look);
    const isOther = dress(look);
    lay();
    const calm = isCalm();
    moves = { ...RESPONSES[(!calm && response(look)) || "instant"], hold: hold(look) ?? 0, drops: calm };
    const now = performance.now();
    const had = floor;
    floor = given.now.scale.low < QUIETEST ? DEEPEST : QUIETEST;
    sides(value, floor).forEach((loud, i) => {
      if (floor !== had) bars[i].now.begin(floor);
      bars[i].now.tell(loud, now);
      if (1 - loud <= CLIPS / -floor) until[i] = now + LIGHTS;
    });
    if (isOther) drawing.now();
    else drawing.wake();
    mark(node, "data-old", isOld ? "" : undefined);
  });

  const calmer = onCalm(() => scope.changed([CALM]));
  const again = () => drawing.now();
  let observer: ResizeObserver | undefined;
  if (canvas && face) {
    observer = new ResizeObserver(([{ contentRect }]) => {
      face.size(contentRect.width, contentRect.height);
      again();
    });
    observer.observe(canvas);
    // Nothing is drawn while nobody can see it, so what it is by then is drawn when somebody can again.
    document.addEventListener("visibilitychange", again);
    going.current = {
      away: (isAway) => {
        if (face.isAway === isAway) return;
        face.isAway = isAway;
        again();
      },
    };
  }
  return () => {
    stop();
    calmer();
    drawing.close();
    segments.close();
    observer?.disconnect();
    document.removeEventListener("visibilitychange", again);
  };
}

/** How loud something is, left and right: two bars, or what the widget says of its drawing. */
export function MeterElement({ spec, scope }: { spec: Meter; scope: Scope }) {
  const { upright, look } = spec;
  const [isAway, going] = [
    [useContext(Dark), useContext(Covered), useContext(Behind)].some(Boolean),
    useRef<Going>(undefined),
  ];
  const hasLevels = spec.levels !== undefined || typeof own(scope.card.values, spec.meter)?.levels === "object";
  const roles = hasLevels ? ROLES : ROLES.slice(0, 1);
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => (node ? begin(node, spec, scope, hasLevels, going) : undefined),
    [spec, scope, hasLevels, going],
  );
  // Another drawing has to be told as well.
  // biome-ignore lint/correctness/useExhaustiveDependencies: see above.
  useEffect(() => going.current?.away(isAway), [isAway, ref]);
  // Some themes draw what is amber by its colour, and others by what it means.
  const fill = (state?: string) => <div data-part="bar-fill" data-state={state} />;
  const bar = () => (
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
    <div className="meter" {...common(spec)} data-upright={upright ? "" : undefined} ref={ref}>
      {look ? (
        LETTERS.map((letter) => (
          <div key={letter} className="side">
            {look.sides !== undefined && (
              <span className="letter" data-part="label">
                {letter}
              </span>
            )}
            {bar()}
            {look.clip !== undefined && <i className="light" />}
            {look.readings !== undefined && <span className="reading" data-part="label" />}
          </div>
        ))
      ) : (
        <>
          {bar()}
          {bar()}
        </>
      )}
      {look && <canvas />}
      {spec.axis !== undefined && <div className="numbers" data-part="label" />}
    </div>
  );
}
