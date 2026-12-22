import { useMemo } from "react";
import type { Spectrum } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Outfit } from "../../theme/wardrobe";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { Bars } from "./bars";

/** Sound by pitch, up to 20 times a second, in the theme's own style. */
export function SpectrumElement({ spec, scope }: { spec: Spectrum; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      if (!node) return undefined;
      const canvas = node.firstElementChild as HTMLCanvasElement;
      const [bars, read] = [new Bars(canvas), scope.raw(spec.spectrum)];
      let worn: [Outfit | undefined, string | null] | undefined;
      const observer = new ResizeObserver(([{ contentRect }]) => bars.size(contentRect.width, contentRect.height));
      observer.observe(canvas);
      const stop = scope.add((look: Look) => {
        const [{ value, isOld }, outfit] = [read(look), scope.worn(look)];
        // A card with colours of its own says so on itself.
        const dress = node.closest(".card")?.getAttribute("data-dress") ?? null;
        if (worn?.[0] !== outfit || worn?.[1] !== dress) bars.wear(outfit?.whole.elements.spectrum ?? {});
        worn = [outfit, dress];
        bars.show(value);
        mark(node, "data-old", isOld ? "" : undefined);
      });
      // Nothing is drawn while nobody can see it, so what it is by then is drawn when somebody can again.
      const seen = () => bars.draw();
      document.addEventListener("visibilitychange", seen);
      return () => {
        stop();
        observer.disconnect();
        document.removeEventListener("visibilitychange", seen);
      };
    },
    [spec.spectrum, scope],
  );
  return (
    <div className="spectrum" data-part="spectrum" aria-hidden="true" {...common(spec)} ref={ref}>
      <canvas />
    </div>
  );
}
