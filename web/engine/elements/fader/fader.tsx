import type { Fader } from "../../../formats/types";
import { both } from "../../actions/use";
import type { Scope } from "../../scope";
import { hasUnder } from "../../theme/under";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common, isLoud, lastWord } from "../common";
import { dragged } from "../dragged";
import { Drawn } from "../drawn";
import { Line } from "../text/text";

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

/** An upright slider that sends its command while it is dragged. */
export function FaderElement({ spec, scope }: { spec: Fader; scope: Scope }) {
  const own = scope.card.values?.[spec.fader]?.label ?? scope.names.info(spec.fader).label;
  // Under it stands what the widget says, or the value's own name, but never the name it has in the files.
  const label = spec.label ?? own;
  let moved: ReturnType<typeof dragged> | undefined;
  const start = (node: HTMLDivElement) => {
    const slide = node.firstElementChild as HTMLElement;
    const drawn = new Drawn(slide);
    const given = { name: spec.fader, command: spec.do, with: spec.with, isUpright: true };
    moved = dragged(node, given, scope, () => endsOf(node, slide));
    const { mine, show } = moved;
    const [read, readState] = [scope.value(spec.fader, spec, mine), scope.states(spec.state)];
    const name = scope.text(label ?? lastWord(spec.fader));
    return (look: Look) => {
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const isHeld = show(now, look, name);
      const isKnown = now.state !== "missing";
      const share = isKnown ? now.share : 0;
      const loud = given.find(isLoud);
      node.style.setProperty("--share", share.toFixed(4));
      mark(node, "data-state", states(now.state || "normal", ...given));
      mark(node, "data-role", loud ?? (given.includes("off") ? "off" : now.role));
      mark(node, "data-old", now.isOld ? "" : undefined);
      scope.means(node, now.state, ...given);
      drawn.wear(outfit?.kit.own("fader"));
      drawn.show(share, loud ?? (isKnown ? "normal" : "missing"), isHeld ? "pressed" : "idle");
    };
  };
  const ends = () => () => {
    moved?.end();
    moved = undefined;
  };
  return (
    <div className="fader" data-part="fader" {...common(spec)} ref={both(scope.write(start), ends)}>
      <div className="slide">
        <i className="track">
          <i />
        </i>
        <i className="knob" />
      </div>
      {label && <Line part="label" template={label} scope={scope} />}
      <input type="range" aria-orientation="vertical" />
      <i className="focus" />
    </div>
  );
}
