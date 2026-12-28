// What a slider and a bar that can be dragged have in common: a value that a finger moves, and the browser's own slider over it for the
// keyboard and for a screen reader.
import { Drag, stepOf } from "../actions/drag";
import { ready } from "../actions/run";
import type { Scope, Shown } from "../scope";
import type { Look } from "../values/readers";
import { mark } from "../write";
import { numberOf } from "./sound/given";

interface Moved {
  name: string;
  command: string;
  with?: Record<string, string | number | boolean>;
  isUpright: boolean;
  /** How far an arrow key and the wheel move it, in the unit that is shown. */
  step?: number | string;
}

const WAYS: Record<string, number> = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 };
/** So many px are one notch of a wheel, where the browser tells it in px. */
const NOTCH = 100;

/** Whether it is in something that the wheel would scroll. */
function scrolls(node: HTMLElement): boolean {
  for (let at = node.parentElement; at; at = at.parentElement) {
    if (at.scrollHeight > at.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(at).overflowY)) return true;
    if (at.classList.contains("card")) return false;
  }
  return false;
}

let last = 0;

/** `ends`: the px its lowest and its highest stand at. The whole of the node, when nobody says. */
export function dragged(
  node: HTMLElement,
  { name, command, with: given, isUpright, step }: Moved,
  scope: Scope,
  ends?: () => [number, number],
) {
  const key = `dragged ${++last}`;
  const input = node.querySelector<HTMLInputElement>(":scope > input") as HTMLInputElement;
  let shown: Shown | undefined;
  const scale = () => {
    const { low = 0, high } = shown?.ends ?? {};
    if (!shown || shown.state === "missing" || high === undefined || high <= low) return undefined;
    return { low, high, step: stepOf(low, high, shown.how.way.format), times: shown.how.times || 1 };
  };
  const whole = (): [number, number] => {
    const { left, right, top, bottom } = node.getBoundingClientRect();
    return isUpright ? [bottom, top] : [left, right];
  };
  const drag = new Drag({
    node,
    fingers: scope.fingers,
    isUpright,
    scale,
    ends: ends ?? whole,
    ready: (value) => ready(command, given, scope, { value }),
    changed: () => scope.changed([key]),
  });
  const typed = () => drag.type(input.valueAsNumber);
  input.addEventListener("input", typed);
  const readStep = step === undefined ? undefined : numberOf(scope, step, 0, Number.MAX_VALUE);
  /** One step up or down from what is shown. Whether it could be moved. */
  const by = (steps: number): boolean => {
    const own = readStep && scope.now(readStep);
    if (!own || !scale() || typeof shown?.value !== "number") return false;
    const { mine } = drag;
    drag.type((mine === undefined ? shown.value : mine * (shown.how.times || 1)) + steps * own);
    return true;
  };
  const keyed = (event: KeyboardEvent) => {
    const way = WAYS[event.key];
    if (way && by(way)) event.preventDefault();
  };
  let turned = 0;
  const wheeled = (event: WheelEvent) => {
    // With Ctrl it is the browser's own, and a list that scrolls is meant itself.
    if (event.ctrlKey || event.deltaY === 0 || scrolls(node)) return;
    const notch = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? NOTCH : 1;
    // A touchpad gives many small ones. Turned round, it begins anew.
    turned = Math.sign(turned) === -Math.sign(event.deltaY) ? event.deltaY : turned + event.deltaY;
    const steps = Math.trunc(turned / notch);
    turned -= steps * notch;
    if (steps === 0 ? scale() !== undefined : by(-Math.sign(steps))) event.preventDefault();
  };
  if (readStep) {
    input.addEventListener("keydown", keyed);
    node.addEventListener("wheel", wheeled, { passive: false });
  }
  const leave = scope.fingers.add(node, drag);
  const readName = scope.text(name);
  const raw = scope.raw(name);
  return {
    mine: () => drag.mine,
    /** Writes what is shown into the slider. */
    show(now: Shown, look: Look, label = readName) {
      look.own(key);
      shown = now;
      drag.hears(raw(look).value);
      const range = scale();
      input.disabled = !range;
      input.min = String(range?.low ?? 0);
      input.max = String(range?.high ?? 100);
      input.step = String(range?.step ?? 1);
      input.value = String(typeof now.value === "number" ? now.value : input.min);
      mark(input, "aria-label", label(look).text);
      mark(input, "aria-valuetext", `${now.text} ${now.unit}`.trim());
      mark(node, "data-off", range ? undefined : "");
      return drag.isHeld;
    },
    end() {
      input.removeEventListener("input", typed);
      input.removeEventListener("keydown", keyed);
      node.removeEventListener("wheel", wheeled);
      leave();
      drag.close();
    },
  };
}
