import type { Gauge } from "../../../formats/types";
import { Icon } from "../../icons/icon";
import { pace } from "../../pace";
import type { Scope } from "../../scope";
import { READ, readOnAll } from "../../theme/colors";
import type { Drawing, Slot } from "../../theme/drawing";
import type { Outfit } from "../../theme/wardrobe";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common, givenRole, isLoud } from "../common";
import { Drawn } from "../drawn";
import { Figure, figure } from "../number/number";
import { Line } from "../text/text";
import { goesSmoothly } from "../trend/trend";

/** Which gauge of the page it is. */
const numberOf = (node: Element) => [...(node.getRootNode() as ShadowRoot).querySelectorAll(".gauge")].indexOf(node);

/** The place for an icon: the drawing's own, or a square about the middle of where the number would be. */
function iconSlot({ slots }: Drawing): Slot | undefined {
  const number = slots.get("number");
  if (slots.has("icon") || !number) return slots.get("icon");
  const { x, y, width, height, on } = number;
  const side = Math.min(width, height * 1.5);
  return { x: x + (width - side) / 2, y: y + (height - side) / 2, width: side, height: side, on };
}

/** Puts the texts where the drawing has a place for them, in colours that can be read on what it says is there. */
function putTexts(node: HTMLElement, drawing: Drawing | undefined, outfit: Outfit | undefined) {
  const middle = node.querySelector(".middle") as HTMLElement;
  const put = (at: HTMLElement | SVGElement, name: string, value: string | undefined) =>
    value === undefined ? at.style.removeProperty(name) : at.style.setProperty(name, value);
  put(middle, "--w", drawing && String(drawing.width));
  put(middle, "--h", drawing && String(drawing.height));
  const slots = [
    ["number", middle.querySelector(".number")],
    ["label", middle.querySelector(".text")],
    ["icon", middle.querySelector("svg")],
  ] as [string, HTMLElement | SVGElement | null][];
  for (const [name, text] of slots) {
    if (!text) continue;
    const slot = drawing && (name === "icon" ? iconSlot(drawing) : drawing.slots.get(name));
    mark(text, "data-slotted", slot ? "" : drawing && "none");
    for (const side of ["x", "y", "width", "height"] as const) put(text, `--${side}`, slot && String(slot[side]));
    const palette = outfit?.whole.palette ?? {};
    const on = slot?.on && palette[slot.on];
    const moved = on ? { ...palette, ...readOnAll(palette, [on], 4.5) } : undefined;
    for (const role of READ) put(text, `--text-${role}`, moved?.[role]);
  }
}

/** A ring that fills from the top, with its number or an icon in the middle, or what the theme draws for it. */
export function GaugeElement({ spec, scope }: { spec: Gauge; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const ring = node.querySelector(".filled") as SVGCircleElement;
    const middle = node.querySelector(".number") as HTMLElement | null;
    const write = middle && figure(middle, scope);
    const drawn = new Drawn(node);
    const [read, readState] = [scope.value(spec.gauge, spec), scope.states(spec.state)];
    return (look: Look) => {
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const drawing = outfit?.kit.gauge(() => numberOf(node), scope.look(look)?.ringThick);
      if (drawn.wear(drawing)) putTexts(node, drawing, outfit);
      const isKnown = now.state !== "missing";
      pace(node, isKnown ? now.share : 0, { long: Math.PI, isSmooth: () => goesSmoothly(scope, look, node) });
      drawn.show(isKnown ? now.share : 0, given.find(isLoud) ?? (now.state || "normal"), isKnown ? "lit" : undefined);
      if (write) write(now, given);
      else scope.means(node, now.state, ...given);
      // The longer the number, the smaller it is written, so it stays inside the ring.
      middle?.style.setProperty("--length", middle.getAttribute("data-length"));
      mark(node, "data-role", givenRole(given) ?? now.role);
      mark(ring.parentElement as Element, "data-old", now.isOld ? "" : undefined);
      mark(ring, "data-empty", now.share === 0 ? "" : undefined);
      ring.style.setProperty("stroke-dashoffset", (100 - now.share * 100).toFixed(2));
    };
  };
  const label = spec.label ?? scope.label(spec.gauge);
  return (
    <div className="gauge" {...common(spec)} data-of={spec.icon && "icon"} ref={scope.write(start)}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className="track" cx="50" cy="50" r="45" />
        <circle className="filled" cx="50" cy="50" r="45" pathLength="100" transform="rotate(-90 50 50)" />
      </svg>
      <div className="middle">
        {spec.icon ? (
          <Icon name={spec.icon} scope={scope} />
        ) : (
          <>
            <div className="number">
              <Figure />
            </div>
            {label && <Line part="label" template={label} scope={scope} />}
          </>
        )}
      </div>
    </div>
  );
}
