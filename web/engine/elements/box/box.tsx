import type { Col as ColSpec, Row as RowSpec } from "../../../formats/types";
import { both, useTouched } from "../../actions/use";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import { mark, states } from "../../write";
import { BackdropLayer } from "../backdrop/backdrop";
import { common } from "../common";

/** Elements in a line, across or down. A tile has a surface of its own, and can be touched. */
function Line({ spec, of, scope, name }: { spec: RowSpec | ColSpec; of: RowSpec["row"]; scope: Scope; name: string }) {
  const { gap, align, justify, box, state, backdrop } = spec;
  const start = (node: HTMLDivElement) => {
    const read = scope.states(state);
    return (look: Parameters<typeof read>[0]) => {
      const now = read(look);
      mark(node, "data-state", states(...now));
      scope.means(node, ...now);
      // A plain one has its surface only while it has a state.
      mark(node, "data-part", box === "tile" || (box === "plain" && now.length > 0) ? "tile" : undefined);
    };
  };
  const { style, ...rest } = common(spec);
  const touched = useTouched(spec, scope);
  return (
    <div
      className={name}
      {...rest}
      style={gap === undefined ? style : { ...style, gap }}
      data-align={align}
      data-justify={justify}
      data-pictured={backdrop?.image ? "" : undefined}
      ref={both(scope.write(start), touched?.ref)}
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
