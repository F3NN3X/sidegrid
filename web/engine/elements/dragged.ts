// What a slider and a bar that can be dragged have in common: a value that a finger moves, and the browser's own slider over it for the
// keyboard and for a screen reader.
import { Drag, stepOf } from "../actions/drag";
import { ready } from "../actions/run";
import type { Scope, Shown } from "../scope";
import type { Look } from "../values/readers";
import { mark } from "../write";

interface Moved {
  name: string;
  command: string;
  with?: Record<string, string | number | boolean>;
  isUpright: boolean;
}

let last = 0;
/** What a reader of what is dragged to waits for. */
export const draggedTo = (place: string) => `dragged to ${place}`;

/** `ends`: the px its lowest and its highest stand at. The whole of the node, when nobody says. */
export function dragged(
  node: HTMLElement,
  { name, command, with: given, isUpright }: Moved,
  scope: Scope,
  ends?: () => [number, number],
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
    changed: () => scope.changed([key, ...tell(drag.mine)]),
  });
  const typed = () => drag.type(input.valueAsNumber);
  input.addEventListener("input", typed);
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
      leave();
      drag.close();
      tell(undefined);
    },
  };
}
