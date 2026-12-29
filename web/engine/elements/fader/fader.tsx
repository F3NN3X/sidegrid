import type { CSSProperties } from "react";
import type { Fader } from "../../../formats/types";
import { both } from "../../actions/use";
import type { Scope } from "../../scope";
import { tintedBy } from "../../theme/tint";
import { hasUnder } from "../../theme/under";
import type { Look } from "../../values/readers";
import { mark, say, states } from "../../write";
import { Segments } from "../bar/segments";
import { common, isLoud, lastWord } from "../common";
import { dragged } from "../dragged";
import { Drawn } from "../drawn";
import { switchOf, wordOf } from "../sound/given";
import { Line } from "../text/text";
import { Dial, ringOf, STYLES, saying, Track, warming } from "./faces";

/** Where the handle stands at its lowest and at its highest, also of one that a theme draws. */
function endsOf(node: HTMLElement, slide: HTMLElement): [number, number] {
  const copy = hasUnder(slide)?.drawing.firstElementChild as SVGSVGElement | null | undefined;
  const handle = copy?.querySelector("[data-moves]") ?? slide.querySelector(".knob");
  const of = copy ?? node;
  const had = of.style.getPropertyValue("--share");
  // Nothing of it is seen: it is put back before the page is drawn.
  const at = (share: number) => {
    of.style.setProperty("--share", String(share));
    const { top, height } = (handle ?? slide).getBoundingClientRect();
    return top + height / 2;
  };
  const ends: [number, number] = [at(0), at(1)];
  of.style.setProperty("--share", had);
  if (Math.abs(ends[0] - ends[1]) > 1) return ends;
  const { top, bottom } = slide.getBoundingClientRect();
  return [bottom, top];
}

/** Where its scale has a line, from its lowest to its highest. Every other one has its number. */
const LINES = [0, 0.25, 0.5, 0.75, 1];

/** Puts the scale where the handle goes, whoever draws that. */
function placeScale(node: HTMLElement, slide: HTMLElement) {
  const { top, height } = slide.getBoundingClientRect();
  if (height === 0) return;
  const [low, high] = endsOf(node, slide).map((at) => (((at - top) / height) * 100).toFixed(1));
  slide.style.setProperty("--low", `${low}%`);
  slide.style.setProperty("--high", `${high}%`);
}

/** An upright slider that sends its command while it is dragged. */
export function FaderElement({ spec, scope }: { spec: Fader; scope: Scope }) {
  const own = scope.given(spec.fader);
  // Under it stands what the widget says, or the value's own name, but never the name it has in the files.
  const label = spec.label ?? own;
  let moved: ReturnType<typeof dragged> | undefined;
  let sizes: ResizeObserver | undefined;
  let close: (() => void) | undefined;
  const start = (node: HTMLDivElement) => {
    const slide = node.firstElementChild as HTMLElement;
    const drawn = new Drawn(slide);
    const [style, track, isHollow, isScaled, hasNumber] = [
      wordOf(scope, spec.look?.style, STYLES),
      wordOf(scope, spec.look?.track, ["warmth"]),
      switchOf(scope, spec.look?.hollow),
      switchOf(scope, spec.axis),
      switchOf(scope, spec.look?.number),
    ];
    const [says, warm] = [saying(slide), warming(slide)];
    const numbers = [...slide.querySelectorAll(".scale > span")];
    let share = 0;
    const light = () => slide.style.setProperty("--lit", segments.snap(share).toFixed(4));
    const segments = new Segments(slide, slide.querySelector(".track") as HTMLElement, true, light);
    if (spec.axis !== undefined) {
      sizes = new ResizeObserver(() => placeScale(node, slide));
      sizes.observe(slide);
    }
    close = () => segments.close();
    const given = { name: spec.fader, command: spec.do, with: spec.with, isUpright: true, step: spec.step };
    moved = dragged(
      node,
      given,
      scope,
      () => endsOf(node, slide),
      () => ringOf(slide),
    );
    const { mine, show } = moved;
    const [read, readState] = [scope.value(spec.fader, spec, mine), scope.states(spec.state)];
    const name = scope.text(label ?? lastWord(spec.fader));
    return (look: Look) => {
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const isHeld = show(now, look, name);
      const isKnown = now.state !== "missing";
      share = isKnown ? now.share : 0;
      const ramp = warm(track(look) !== undefined, now.ends);
      const own = style(look) ?? (ramp && "round");
      // Round a dial there is no room for them.
      const hasScale = isScaled(look) && own !== "dial";
      const loud = given.find(isLoud);
      node.style.setProperty("--share", share.toFixed(4));
      mark(node, "data-state", states(now.state || "normal", ...given));
      mark(node, "data-role", loud ?? (given.includes("off") ? "off" : now.role));
      mark(node, "data-old", now.isOld ? "" : undefined);
      scope.means(node, now.state, ...given);
      const isAnother = drawn.wear(own ? undefined : outfit?.kit.own("fader"));
      if (spec.look) {
        const wasOwn = mark(slide, "data-style", own);
        mark(slide, "data-hollow", isHollow(look) ? "" : undefined);
        const palette = scope.palette(look) ?? outfit?.whole.palette ?? {};
        const tint = own === "segments" ? tintedBy(node, look, palette) : palette;
        segments.wear(own === "segments" ? outfit?.kit.cells() : undefined, tint, undefined);
        light();
        if (says.has) {
          const isSaid = hasNumber(look) && (own === "fill" || own === "dial");
          mark(slide, "data-says", isSaid ? "" : undefined);
          if (isSaid) {
            says.write(now);
            const of = [palette, tintedBy(node, look, palette), ramp, own, node.getAttribute("data-role")];
            says.ink(palette, ramp, own === "fill", of);
          }
        }
        if (wasOwn && hasScale) placeScale(node, slide);
      }
      if (spec.axis !== undefined) {
        const wasScaled = mark(node, "data-scaled", hasScale ? "" : undefined);
        const { low = 0, high = 100 } = now.ends;
        numbers.forEach((one, i) => {
          say(one, String(Math.round(low + (high - low) * LINES[i * 2])));
        });
        if (hasScale && (wasScaled || isAnother)) placeScale(node, slide);
      }
      drawn.show(share, loud ?? (isKnown ? "normal" : "missing"), isHeld ? "pressed" : "idle");
    };
  };
  const ends = () => () => {
    moved?.end();
    sizes?.disconnect();
    close?.();
    [moved, sizes, close] = [undefined, undefined, undefined];
  };
  return (
    <div className="fader" data-part="fader" {...common(spec)} ref={both(scope.write(start), ends)}>
      <div className="slide">
        <Track spec={spec} />
        <i className="knob" />
        <Dial spec={spec} />
        {spec.axis !== undefined && (
          <div className="scale" data-part="label" aria-hidden="true">
            {LINES.map((at) => (
              <b key={at} style={{ "--at": at } as CSSProperties} />
            ))}
            {LINES.filter((_, i) => i % 2 === 0).map((at) => (
              <span key={at} style={{ "--at": at } as CSSProperties} />
            ))}
          </div>
        )}
      </div>
      {label && <Line part="label" template={label} scope={scope} />}
      <input type="range" aria-orientation="vertical" />
      <i className="focus" />
    </div>
  );
}
