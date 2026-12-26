import type { CSSProperties } from "react";
import type { ElementSize, ElementState, Text } from "../../../formats/types";
import type { Scope } from "../../scope";
import { inked } from "../../theme/tint";
import type { Look } from "../../values/readers";
import { zoneOf } from "../../values/zone";
import { mark, say, states } from "../../write";
import { common } from "../common";
import { switchOf } from "../sound/given";
import { sayBlinking } from "./colons";

interface Line {
  /** The part it is for the theme. */
  part: "text" | "title" | "label" | "chip" | "note";
  template: string;
  size?: ElementSize["size"];
  align?: Text["align"];
  lines?: number;
  state?: ElementState["state"];
  zone?: string;
  blink?: Text["blink"];
  tint?: string;
  /** Hidden as long as none of its values is known. */
  isExtra?: boolean;
  scope: Scope;
  rest?: { "data-drop"?: number; style?: CSSProperties };
}

/** Has a text wear the colour that a value holds. */
function inking(node: HTMLElement, tint: string, scope: Scope) {
  const read = scope.raw(tint);
  let worn: unknown[] = [];
  return (look: Look) => {
    const [{ value }, outfit, palette, ground] = [
      read(look),
      scope.worn(look),
      scope.palette(look),
      scope.ground(look),
    ];
    const now = [value, outfit, palette, ...ground];
    if (now.length === worn.length && now.every((one, i) => one === worn[i])) return;
    worn = now;
    const ink = outfit && palette && inked(outfit.whole, palette, value, ground);
    node.style.setProperty("--ink-card", ink?.card ?? "");
    node.style.setProperty("--ink-tile", ink?.tile ?? "");
    mark(node, "data-inked", ink ? "" : undefined);
  };
}

/** A text with its values in it, as every element writes one. */
export function Line({
  part,
  template,
  size = "S",
  align,
  lines,
  state,
  zone,
  blink,
  tint,
  isExtra,
  scope,
  rest,
}: Line) {
  const start = (node: HTMLSpanElement) => {
    const [read, readState] = [
      scope.text(template, zone === undefined ? undefined : zoneOf(zone, scope)),
      scope.states(state),
    ];
    const blinks = switchOf(scope, blink);
    const ink = tint === undefined ? undefined : inking(node, tint, scope);
    let knew: number | undefined;
    return (look: Look) => {
      const { text, known } = read(look);
      // A row that isn't seen can have room once it says less: the rows are counted again.
      if ((blinks(look) ? sayBlinking : say)(node, text) && lines && lines > 1 && node.closest("[data-beyond]"))
        scope.recount();
      mark(node, "data-empty", isExtra && known === 0 ? "" : undefined);
      const now = readState(look);
      mark(node, "data-state", states(...now));
      scope.means(node, ...now);
      ink?.(look);
      // Each of its values changes how long it is once: when it is there for the first time.
      if (knew !== undefined && known > knew) scope.learnt();
      knew = Math.max(knew ?? 0, known);
    };
  };
  const isLive = template.includes("{") ? "" : undefined;
  return (
    <span
      className="text"
      {...rest}
      style={lines && lines > 1 ? ({ ...rest?.style, "--lines": lines } as CSSProperties) : rest?.style}
      data-part={part}
      data-size={size}
      data-align={align}
      data-lines={lines && lines > 1 ? lines : undefined}
      data-live={isLive}
      ref={scope.write(start)}
    />
  );
}

export function TextElement({ spec, scope }: { spec: Text; scope: Scope }) {
  const { text, style = "text", size, align, lines, state, zone, blink, tint } = spec;
  return (
    <Line
      part={style}
      template={text}
      {...{ size, align, lines, state, zone, blink, tint, scope }}
      rest={common(spec)}
    />
  );
}
