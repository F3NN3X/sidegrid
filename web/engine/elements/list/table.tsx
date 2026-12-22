import { memo, type ReactNode, useMemo } from "react";
import type { Column, Table } from "../../../formats/types";
import { both, useTouched } from "../../actions/use";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import { Line } from "../text/text";
import { List } from "./list";
import { useStated } from "./repeat";

/** How wide a column is: its share of what is left, or what stands in it. One that was dropped has no width (see showColumns). */
const track = ({ grow }: Column, i: number) => `var(--column-${i}, ${grow ? `minmax(0, ${Number(grow)}fr)` : "auto"})`;

/** The cells of a line, one in each column that this card shows. */
function useCells({ columns }: Table, scope: Scope, inside: (column: Column) => ReactNode) {
  const shown = columns.filter(({ id }) => !id || !scope.card.hide?.includes(id));
  return shown.map((column, i) => (
    <div
      // biome-ignore lint/suspicious/noArrayIndexKey: the columns of a table keep their order.
      key={i}
      className="cell"
      data-drop={column.drop}
      data-align={column.align}
      style={{ gridColumn: i + 1 }}
    >
      {inside(column)}
    </div>
  ));
}

const Row = memo(function Row({ spec, scope }: { spec: Table; scope: Scope }) {
  const [state, touched] = [useStated(spec.state, scope), useTouched(spec, scope)];
  const ref = useMemo(() => both<HTMLDivElement>(state, touched?.ref), [state, touched]);
  return (
    <div className="line item" data-part="row" ref={ref} {...touched?.props}>
      {useCells(spec, scope, ({ cell }) => (
        <Element spec={cell} scope={scope} />
      ))}
    </div>
  );
});

function Head({ spec, scope }: { spec: Table; scope: Scope }) {
  return (
    <div className="line head" data-part="row-head">
      {useCells(spec, scope, ({ head }) => head && <Line part="label" template={head} size="XS" scope={scope} />)}
    </div>
  );
}

/** Rows that line up: the head and every row have the columns of the whole table. */
export function TableElement({ spec, scope }: { spec: Table; scope: Scope }) {
  const start = useMemo(() => {
    const shown = spec.columns.filter(({ id }) => !id || !scope.card.hide?.includes(id));
    return (node: HTMLDivElement) => {
      node.style.setProperty("grid-template-columns", shown.map(track).join(" "));
      return () => node.style.removeProperty("grid-template-columns");
    };
  }, [spec, scope]);
  const head = spec.columns.some((column) => column.head) && <Head spec={spec} scope={scope} />;
  return (
    <List name={spec.table} spec={spec} scope={scope} kind="table" head={head} start={start} rest={{}}>
      {(own, key) => <Row key={key} spec={spec} scope={own} />}
    </List>
  );
}
