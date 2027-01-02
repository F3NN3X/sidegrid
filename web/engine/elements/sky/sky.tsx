import { useContext, useEffect, useMemo, useRef } from "react";
import type { Sky } from "../../../formats/types";
import type { Scope } from "../../scope";
import { Behind, useSeen } from "../../seen";
import { luminance } from "../../theme/colors";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { isCalm, numberOf, onCalm, switchOf, wordOf } from "../sound/given";
import { type How, Moving } from "./moving";
import { toldBy } from "./weather";

const SHOWS = ["clear", "cloud", "rain", "snow", "hail", "storm", "fog"] as const;
const BLOWS = ["none", "left", "right"] as const;
/** What a reader asks for that looks at whether the user wants less movement, to run again when that is another. */
const CALM = "calm sky";

/** m/s. More than the most wouldn't look like more. */
const [CHOSEN, MOST] = [8, 15];

/** How fast the wind blows to the right. `from` is where it comes from, in degrees from the north. */
export function asideOf(speed: number | undefined, from: number | undefined): number {
  if (speed === undefined || from === undefined) return 0;
  return -Math.sin((from * Math.PI) / 180) * Math.min(speed, MOST) || 0;
}

/** On some days near the poles the sun only rises or only sets. Where nobody knows either, it is day. */
const isUp = (now: number, rise: unknown, set: unknown) =>
  (typeof rise !== "number" || now >= rise) && (typeof set !== "number" || now < set);

function howOf(spec: Sky, scope: Scope): (look: Look) => How {
  const [kind, holds] = [scope.raw(spec.kind), spec.if === undefined ? undefined : scope.condition(spec.if)];
  const [show, blows] = [wordOf(scope, spec.show, SHOWS), wordOf(scope, spec.blows, BLOWS)];
  const sun = spec.sun?.map((name) => scope.raw(name));
  const stays = wordOf(scope, spec.stays, ["up", "down"]);
  /** The clock is only asked where nothing else says it. */
  const isDark = (look: Look) => {
    const all = stays(look);
    if (all || !sun) return all === "down";
    return !isUp(look.now(), sun[0](look).value, sun[1](look).value);
  };
  const [wind, from] = [numberOf(scope, spec.wind, 0, 100), numberOf(scope, spec.from, 0, 360)];
  const [strength, speed] = [numberOf(scope, spec.strength, 25, 150), numberOf(scope, spec.speed, 25, 200)];
  const [lightning, clouds] = [switchOf(scope, spec.lightning ?? true), switchOf(scope, spec.clouds ?? true)];
  return (look) => {
    const told = holds?.(look) === false ? {} : toldBy(kind(look).value);
    const isNight = told.kind !== undefined && (told.isNight ?? isDark(look));
    const { text = "#ffffff", label = text, card = "#000000" } = scope.palette(look) ?? {};
    const shown = show(look);
    const chosen = blows(look);
    look.own(CALM);
    return {
      kind: told.kind && (shown ?? told.kind),
      isNight,
      wind: chosen === undefined ? asideOf(wind(look), from(look)) : { none: 0, left: -CHOSEN, right: CHOSEN }[chosen],
      strength: (strength(look) ?? 100) / 100,
      speed: (speed(look) ?? 100) / 100,
      hasLightning: lightning(look),
      // Who asks for clouds or fog has them.
      hasClouds: shown === "cloud" || shown === "fog" || clouds(look),
      isLight: luminance(text) < luminance(card),
      text,
      label,
      card,
      isCalm: isCalm(),
    };
  };
}

/** A sky that follows the weather, behind all of a card. */
export function SkyLayer({ spec, scope, isCovered }: { spec: Sky; scope: Scope; isCovered: boolean }) {
  const [layer, drawn] = [useRef<HTMLDivElement>(null), useRef<Moving>(undefined)];
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      layer.current = node;
      if (!node) return undefined;
      const canvas = node.firstElementChild as HTMLCanvasElement;
      const [moving, how] = [new Moving(canvas), howOf(spec, scope)];
      drawn.current = moving;
      const observer = new ResizeObserver(([{ contentRect }]) => moving.size(contentRect.width, contentRect.height));
      observer.observe(canvas);
      const stop = scope.add((look: Look) => {
        const isThere = moving.go(how(look));
        mark(node, "data-there", isThere ? "" : undefined);
      });
      const deaf = onCalm(() => scope.changed([CALM]));
      return () => {
        stop();
        deaf();
        observer.disconnect();
        moving.close();
        layer.current = null;
      };
    },
    [spec, scope, layer, drawn],
  );
  const isBehind = useContext(Behind);
  const isSeen = useSeen(layer) && !isCovered && !isBehind;
  // Another drawing has to be told as well.
  // biome-ignore lint/correctness/useExhaustiveDependencies: see above.
  useEffect(() => drawn.current?.away(!isSeen), [isSeen, ref]);
  return (
    <div className="backdrop" aria-hidden="true" ref={ref}>
      <canvas />
    </div>
  );
}
