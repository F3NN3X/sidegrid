import type { Col as ColSpec, Row as RowSpec } from "../../../formats/types";
import { useSwiped } from "../../actions/swiped";
import { both, useTouched } from "../../actions/use";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import { overOf } from "../../theme/over";
import { TINTED, tinted } from "../../theme/tint";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { BackdropLayer } from "../backdrop/backdrop";
import { common } from "../common";
import { wordOf } from "../sound/given";
import { tiling } from "./tile";

/** The surfaces there are. A widget can name a value that says which. */
const BOXES = ["tile", "plain"] as const;

/** Has a tile, or elements without one, wear the colour that a value holds. */
function tinting(node: HTMLElement, tint: string, scope: Scope) {
  const read = scope.raw(tint);
  let worn: unknown[] = [];
  let names: string[] = [];
  return (look: Look, isTile: boolean) => {
    const [{ value }, outfit, palette] = [read(look), scope.worn(look), scope.palette(look)];
    const over = overOf(scope, look);
    const now = [value, outfit, palette, isTile, over];
    if (now.every((one, i) => one === worn[i])) return;
    worn = now;
    const rules = (outfit && palette && tinted(outfit.whole, palette, value, isTile, over)) ?? {};
    for (const name of names) if (!Object.hasOwn(rules, name)) node.style.removeProperty(name);
    names = Object.keys(rules);
    for (const [name, one] of Object.entries(rules)) node.style.setProperty(name, one);
    if (mark(node, "data-tint", names.length > 0 ? String(value) : undefined)) scope.changed([TINTED]);
  };
}

/** Elements in a line, across or down. A tile has a surface of its own, and can be touched. */
function Line({ spec, of, scope, name }: { spec: RowSpec | ColSpec; of: RowSpec["row"]; scope: Scope; name: string }) {
  const { gap, align, justify, box, state, tile, tint, backdrop } = spec;
  const start = (node: HTMLDivElement) => {
    const read = scope.states(state);
    const wear = tint === undefined ? undefined : tinting(node, tint, scope);
    const shape = tile && tiling(node, tile, scope);
    const readBox = wordOf(scope, box, BOXES);
    let had: string | undefined;
    return (look: Look) => {
      const [now, box] = [read(look), readBox(look)];
      wear?.(look, box === "tile");
      mark(node, "data-state", states(...now));
      scope.means(node, ...now);
      // A plain one has its surface only while it has a state.
      mark(node, "data-part", box === "tile" || (box === "plain" && now.length > 0) ? "tile" : undefined);
      const isMoved = shape?.(look, box !== undefined, now);
      // With another surface all has other places.
      if (isMoved || (had !== undefined && had !== String(box))) scope.reshaped();
      had = String(box);
    };
  };
  const { style, ...rest } = common(spec);
  const [touched, swiped] = [useTouched(spec, scope), useSwiped(spec.swipe, scope)];
  return (
    <div
      className={name}
      {...rest}
      style={gap === undefined ? style : { ...style, gap }}
      data-align={align}
      data-justify={justify}
      data-pictured={backdrop?.image ? "" : undefined}
      ref={both(scope.write(start), touched?.ref, swiped)}
      {...touched?.props}
    >
      {backdrop && <BackdropLayer spec={backdrop} scope={scope} />}
      {of.map((spec, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the elements of a widget keep their order.
        <Element key={i} spec={spec} scope={scope} />
      ))}
    </div>
  );
}

export const Row = ({ spec, scope }: { spec: RowSpec; scope: Scope }) => (
  <Line spec={spec} of={spec.row} scope={scope} name="row" />
);
export const Col = ({ spec, scope }: { spec: ColSpec; scope: Scope }) => (
  <Line spec={spec} of={spec.col} scope={scope} name="col" />
);
