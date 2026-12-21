import { type KeyboardEvent, useMemo } from "react";
import type { Col as ColSpec, Row as RowSpec } from "../../../formats/types";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import { mark, states } from "../../write";
import { common } from "../common";

const press = (act: () => void) => (event: KeyboardEvent) => {
  if (event.key !== "Enter" && event.key !== " ") return;
  event.preventDefault();
  act();
};

/** Elements in a line, across or down. A tile has a surface of its own, and can be touched. */
function Line({ spec, of, scope, name }: { spec: RowSpec | ColSpec; of: RowSpec["row"]; scope: Scope; name: string }) {
  const { gap, align, justify, box, state, tap } = spec;
  const act = useMemo(() => scope.touch(tap), [scope, tap]);
  const start = (node: HTMLDivElement) => {
    const read = scope.states(state);
    return (look: Parameters<typeof read>[0]) => {
      const now = read(look);
      mark(node, "data-state", states(...now));
      // A plain one has its surface only while it has a state.
      mark(node, "data-part", box === "tile" || (box === "plain" && now.length > 0) ? "tile" : undefined);
    };
  };
  const { style, ...rest } = common(spec);
  return (
    <div
      className={name}
      {...rest}
      style={gap === undefined ? style : { ...style, gap }}
      data-align={align}
      data-justify={justify}
      ref={scope.write(start)}
      {...(act && { role: "button", tabIndex: 0, onClick: act, onKeyDown: press(act) })}
    >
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
