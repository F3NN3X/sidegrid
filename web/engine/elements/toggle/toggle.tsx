import type { Toggle } from "../../../formats/types";
import { send } from "../../actions/run";
import { both, touches } from "../../actions/use";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common, isLoud, lastWord } from "../common";
import { Drawn } from "../drawn";
import { Line } from "../text/text";

/** Milliseconds that what was switched is shown when the server doesn't say it itself. */
const SETTLES = 3000;
let last = 0;

/** What a finger switched, until the server says the same, or that it wasn't done. */
function switched(spec: Toggle, scope: Scope) {
  const key = `switched ${++last}`;
  let mine: boolean | undefined;
  let now = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const put = (next: boolean | undefined) => {
    clearTimeout(timer);
    mine = next;
    scope.changed([key]);
  };
  return {
    key,
    /** Whether it is shown as on, when the server says this. */
    shown(isOn: boolean) {
      if (mine === isOn) {
        clearTimeout(timer);
        mine = undefined;
      }
      now = mine ?? isOn;
      return now;
    },
    end: () => clearTimeout(timer),
    deed: () => ({
      isSent: true,
      needs: scope.about(scope.command(spec.do))?.confirm,
      run: async (isSure: boolean) => {
        const next = !now;
        put(next);
        const went = await send(spec.do, spec.with, scope, { isSure, value: next });
        if (!went.isDone) put(undefined);
        else if (mine !== undefined) timer = setTimeout(() => put(undefined), SETTLES);
        return went;
      },
    }),
  };
}

/** A switch. It is turned round at once, and back again when that wasn't done. */
export function ToggleElement({ spec, scope }: { spec: Toggle; scope: Scope }) {
  const label = spec.label ?? scope.card.values?.[spec.toggle]?.label ?? scope.names.info(spec.toggle).label;
  const own = switched(spec, scope);
  const start = (node: HTMLDivElement) => {
    const key = node.firstElementChild as HTMLButtonElement;
    const drawn = new Drawn(key.firstElementChild as HTMLElement);
    const [read, readState] = [scope.value(spec.toggle), scope.states(spec.state)];
    const name = scope.text(label ?? lastWord(spec.toggle));
    return (look: Look) => {
      look.own(own.key);
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const isKnown = now.state !== "missing";
      const isOn = own.shown(isKnown && (now.value === true || now.value === "on" || Number(now.value) > 0));
      const loud = given.find(isLoud);
      mark(node, "data-state", states(isKnown ? (isOn ? "on" : "off") : "missing", ...given));
      mark(node, "data-role", loud ?? (isOn ? "on" : "off"));
      mark(node, "data-old", isKnown && now.isOld ? "" : undefined);
      mark(key, "aria-checked", String(isOn));
      mark(key, "aria-label", name(look).text);
      key.disabled = !isKnown;
      scope.means(node, now.state, ...given);
      drawn.wear(outfit?.kit.own("toggle"));
      drawn.show(isOn ? 1 : 0, isOn ? "on" : "off", loud, "idle");
    };
  };
  const of = [scope.names, JSON.stringify([spec.do, spec.with])];
  const touch = (node: HTMLDivElement | null) => {
    if (!node) return undefined;
    const leave = touches(scope.fingers, { tap: own.deed }, of)(node.firstElementChild);
    return () => {
      leave?.();
      own.end();
    };
  };
  return (
    <div
      className="toggle"
      data-part="toggle"
      {...common(spec)}
      data-size={spec.size ?? "M"}
      ref={both(scope.write(start), touch)}
    >
      <button type="button" role="switch" aria-checked="false">
        <span />
      </button>
      {label && <Line part="label" template={label} scope={scope} />}
    </div>
  );
}
