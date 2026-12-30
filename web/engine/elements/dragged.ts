// What a slider and a bar that can be dragged have in common: a value that a finger moves, and the browser's own slider over it for the
// keyboard and for a screen reader.
import { Drag, onward, stepOf } from "../actions/drag";
import { ready } from "../actions/run";
import type { Ring } from "../actions/turn";
import type { Scope, Shown } from "../scope";
import type { Look } from "../values/readers";
import { mark } from "../write";
import { numberOf } from "./sound/given";
import { Wheel } from "./wheel";

interface Moved {
  name: string;
  command: string;
  with?: Record<string, string | number | boolean>;
  isUpright: boolean;
  /** How far an arrow key and the wheel move it, in the unit that is shown. */
  step?: number | string;
}

const WAYS: Record<string, number> = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 };

/** Whether it is in something that the wheel would scroll. */
function scrolls(node: HTMLElement): boolean {
  for (let at = node.parentElement; at; at = at.parentElement) {
    if (at.scrollHeight > at.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(at).overflowY)) return true;
    if (at.classList.contains("card")) return false;
  }
  return false;
}

let last = 0;
/** What a reader of what is dragged to waits for. */
export const draggedTo = (place: string) => `dragged to ${place}`;

/**
 * `ends`: the px its lowest and its highest stand at. The whole of the node, when nobody says. `ring`: where it is turned now, for one that
 * a finger doesn't slide.
 */
export function dragged(
  node: HTMLElement,
  { name, command, with: given, isUpright, step }: Moved,
  scope: Scope,
  ends?: () => [number, number],
  ring?: () => Ring | undefined,
) {
  const key = `dragged ${++last}`;
  const input = node.querySelector<HTMLInputElement>(":scope > input") as HTMLInputElement;
  let shown: Shown | undefined;
  let place: string | undefined;
  /** Tells the others on the card. */
  const tell = (value: number | undefined) => {
    const now = shown && scope.names.placeOf(shown.name);
    const places = [place, now].filter((one) => one !== undefined);
    if (place !== undefined) scope.fingers.dragged.delete(place);
    place = value === undefined ? undefined : now;
    if (place !== undefined && value !== undefined) scope.fingers.dragged.set(place, value);
    return places.map(draggedTo);
  };
  const scale = () => {
    const { low = 0, high } = shown?.ends ?? {};
    if (!shown || shown.state === "missing" || high === undefined || high <= low) return undefined;
    const [fine, times] = [stepOf(low, high, shown.how.way.format), shown.how.times || 1];
    if (!shown.steps) return { low, high, step: fine, near: fine / 2, times };
    const { step, from = low, to = high } = shown.steps;
    // What stands beside the one that was set can be how it was before.
    return { low, high, step, own: { from, ends: [from, to] }, near: Math.min(fine, step) / 4, times };
  };
  const whole = (): [number, number] => {
    const { left, right, top, bottom } = node.getBoundingClientRect();
    return isUpright ? [bottom, top] : [left, right];
  };
  /** What is shown, in the unit it is shown in. */
  const current = () => {
    if (typeof shown?.value !== "number") return undefined;
    const { mine } = drag;
    return mine === undefined ? shown.value : mine * (shown.how.times || 1);
  };
  const drag: Drag = new Drag({
    node,
    fingers: scope.fingers,
    isUpright,
    scale,
    ends: ends ?? whole,
    ring,
    current,
    ready: (value) => ready(command, given, scope, { value }),
    changed: () => scope.changed([key, ...tell(drag.mine)]),
  });
  /** With one of these the key is for the browser or for Windows, such as Alt and the left arrow for the page before. */
  let isTheirs = false;
  /** From between two steps the browser goes less than one of them: only the way it went counts. */
  const typeOn = () => {
    const [range, at, to] = [scale(), current(), input.valueAsNumber];
    const isLess = input.step === "any" && range && at !== undefined && to !== at && Math.abs(to - at) < range.step;
    drag.type(isLess ? onward(at, Math.sign(to - at), range) : to);
  };
  const typed = () => {
    if (!isTheirs) typeOn();
    // The browser moved it all the same.
    else if (typeof shown?.value === "number") input.value = String(shown.value);
  };
  input.addEventListener("input", typed);
  const readStep = step === undefined ? undefined : numberOf(scope, step, 0, Number.MAX_VALUE);
  /** One step up or down from what is shown. Whether it could be moved. */
  const by = (steps: number): boolean => {
    const [own, range, at] = [readStep && scope.now(readStep), scale(), current()];
    if (!range || at === undefined || !(own || range.own)) return false;
    if (range.own) drag.type(onward(at, steps * Math.max(Math.round((own || 0) / range.step), 1), range));
    else drag.type(at + steps * Math.max(own || 0, range.step));
    return true;
  };
  const keyed = (event: KeyboardEvent) => {
    isTheirs = event.altKey || event.ctrlKey || event.metaKey;
    const way = WAYS[event.key];
    if (way && !isTheirs && by(way)) event.preventDefault();
    const range = event.key === "End" && !isTheirs ? scale() : undefined;
    if (!range?.own) return;
    drag.type(range.high);
    event.preventDefault();
  };
  /** A finger or a screen reader can move it next, and that tells no key. */
  const released = () => {
    isTheirs = false;
  };
  const wheel = new Wheel();
  const wheeled = (event: WheelEvent) => {
    // With Ctrl it is the browser's own, and a list that scrolls is meant itself.
    if (event.ctrlKey || event.deltaY === 0 || !(readStep || shown?.steps) || scrolls(node)) return;
    const steps = wheel.steps(event);
    if (steps === 0 ? scale() !== undefined : by(-steps)) event.preventDefault();
  };
  input.addEventListener("keydown", keyed);
  input.addEventListener("keyup", released);
  // Whether its source has steps is known once it is read.
  node.addEventListener("wheel", wheeled, { passive: false });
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
      // The browser puts it on a step. What isn't on one is said as it is.
      if (
        range?.own &&
        typeof now.value === "number" &&
        Math.abs(input.valueAsNumber - now.value) > range.step / 1000
      ) {
        input.step = "any";
        input.value = String(now.value);
      }
      mark(input, "aria-label", label(look).text);
      mark(input, "aria-valuetext", `${now.text} ${now.unit}`.trim());
      mark(node, "data-off", range ? undefined : "");
      return drag.isHeld;
    },
    end() {
      input.removeEventListener("input", typed);
      input.removeEventListener("keydown", keyed);
      input.removeEventListener("keyup", released);
      node.removeEventListener("wheel", wheeled);
      leave();
      drag.close();
      tell(undefined);
    },
  };
}
