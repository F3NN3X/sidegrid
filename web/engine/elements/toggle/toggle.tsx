import type { Toggle } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { doing } from "../command";
import { common, isLoud, lastWord } from "../common";
import { Drawn } from "../drawn";
import { Line } from "../text/text";

/** A switch. It shows whether it is on and sends no command yet: see command.ts. */
export function ToggleElement({ spec, scope }: { spec: Toggle; scope: Scope }) {
  const label = spec.label ?? scope.card.values?.[spec.toggle]?.label ?? scope.names.info(spec.toggle).label;
  const start = (node: HTMLDivElement) => {
    const key = node.firstElementChild as HTMLButtonElement;
    const drawn = new Drawn(key.firstElementChild as HTMLElement);
    const [read, readState] = [scope.value(spec.toggle), scope.states(spec.state)];
    const name = scope.text(label ?? lastWord(spec.toggle));
    return (look: Look) => {
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const isKnown = now.state !== "missing";
      const isOn = isKnown && (now.value === true || now.value === "on" || Number(now.value) > 0);
      const loud = given.find(isLoud);
      mark(node, "data-state", states(isKnown ? (isOn ? "on" : "off") : "missing", ...given));
      mark(node, "data-role", loud ?? (isOn ? "on" : "off"));
      mark(node, "data-old", isKnown && now.isOld ? "" : undefined);
      mark(key, "aria-checked", String(isOn));
      mark(key, "aria-label", name(look).text);
      doing(key, isKnown ? undefined : "unavailable");
      scope.means(node, now.state, ...given);
      drawn.wear(outfit?.kit.own("toggle"));
      drawn.show(isOn ? 1 : 0, isOn ? "on" : "off", loud, "idle");
    };
  };
  return (
    <div className="toggle" data-part="toggle" {...common(spec)} data-size={spec.size ?? "M"} ref={scope.write(start)}>
      <button type="button" role="switch" aria-checked="false">
        <span />
      </button>
      {label && <Line part="label" template={label} scope={scope} />}
    </div>
  );
}
