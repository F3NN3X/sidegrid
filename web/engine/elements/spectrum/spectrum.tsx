import { useMemo } from "react";
import type { Spectrum } from "../../../formats/types";
import type { Scope } from "../../scope";
import { TINTED } from "../../theme/tint";
import type { Outfit } from "../../theme/wardrobe";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { isCalm, numberOf, switchOf } from "../sound/given";
import { Bars, type How } from "./bars";
import { LOUDEST, QUIETEST } from "./shape";

/** How the widget and the card have it, each time something that says so is another. */
function howOf(spec: Spectrum, scope: Scope): (look: Look) => How {
  const number = (given: number | string | undefined, low: number, high: number) => numberOf(scope, given, low, high);
  const [min, max, tilt] = [number(spec.min, QUIETEST, -10), number(spec.max, -40, LOUDEST), number(spec.tilt, 0, 6)];
  const [rise, fall, hold] = [number(spec.rise, 0, 2), number(spec.fall, 0, 5), number(spec.linger, 0, 10)];
  const [bands, gain, boost] = [number(spec.bands, 0, 32), number(spec.gain, 0.1, 4), switchOf(scope, spec.boost)];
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
    };
  };
}

/** Sound by pitch, up to 20 times a second, in the theme's own style. */
export function SpectrumElement({ spec, scope }: { spec: Spectrum; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      if (!node) return undefined;
      const canvas = node.firstElementChild as HTMLCanvasElement;
      const [bars, read, how] = [new Bars(canvas), scope.raw(spec.spectrum), howOf(spec, scope)];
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
        bars.go(how(look));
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
    [spec, scope],
  );
  return (
    <div className="spectrum" data-part="spectrum" aria-hidden="true" {...common(spec)} ref={ref}>
      <canvas />
    </div>
  );
}
