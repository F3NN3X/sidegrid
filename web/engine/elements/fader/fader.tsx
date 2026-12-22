import type { Fader } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { doing } from "../command";
import { common, isLoud } from "../common";
import { Drawn } from "../drawn";
import { Line } from "../text/text";

/** The last part of a value's name, for a value that nobody gave a name: item.level is "Level". */
const lastWord = (name: string) => {
  const word = name.split(".").at(-1) ?? name;
  return word.charAt(0).toUpperCase() + word.slice(1);
};

/** An upright slider. It shows its value and sends no command yet: see command.ts. */
export function FaderElement({ spec, scope }: { spec: Fader; scope: Scope }) {
  const own = scope.card.values?.[spec.fader]?.label ?? scope.names.info(spec.fader).label;
  // Under it stands what the widget says, or the value's own name, but never the name it has in the files.
  const label = spec.label ?? own;
  const start = (node: HTMLDivElement) => {
    const slide = node.firstElementChild as HTMLElement;
    const input = node.querySelector("input") as HTMLInputElement;
    const drawn = new Drawn(slide);
    const [read, readState] = [scope.value(spec.fader, spec), scope.states(spec.state)];
    const name = scope.text(label ?? lastWord(spec.fader));
    return (look: Look) => {
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const isKnown = now.state !== "missing";
      const share = isKnown ? now.share : 0;
      const loud = given.find(isLoud);
      node.style.setProperty("--share", share.toFixed(4));
      mark(node, "data-state", states(now.state || "normal", ...given));
      mark(node, "data-role", loud ?? (given.includes("off") ? "off" : now.role));
      mark(node, "data-old", now.isOld ? "" : undefined);
      input.min = String(now.ends.low ?? 0);
      input.max = String(now.ends.high ?? 100);
      input.value = String(typeof now.value === "number" ? now.value : input.min);
      mark(input, "aria-label", name(look).text);
      mark(input, "aria-valuetext", `${now.text} ${now.unit}`.trim());
      doing(input, isKnown ? undefined : "unavailable");
      scope.means(node, now.state, ...given);
      drawn.wear(outfit?.kit.own("fader"));
      drawn.show(share, loud ?? (isKnown ? "normal" : "missing"), "idle");
    };
  };
  return (
    <div className="fader" data-part="fader" {...common(spec)} ref={scope.write(start)}>
      <div className="slide">
        <i className="track">
          <i />
        </i>
        <i className="knob" />
      </div>
      {label && <Line part="label" template={label} scope={scope} />}
      {/* It isn't to be moved yet, so no finger and no key gets to it. */}
      <input type="range" tabIndex={-1} readOnly aria-orientation="vertical" />
    </div>
  );
}
