import { memo, useMemo } from "react";
import type { Repeat } from "../../../formats/types";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import { within } from "../../theme/paint";
import { mark } from "../../write";
import { List } from "./list";

/** What the state of a list says is said of each of its rows. */
export function useStated(state: Repeat["state"], scope: Scope) {
  return useMemo(() => {
    if (state === undefined) return undefined;
    return scope.write((node: HTMLDivElement) => {
      const read = scope.states(state);
      return (look) => {
        const now = read(look);
        mark(node, "data-state", now.join(" ") || undefined);
        scope.means(node, ...now);
      };
    });
  }, [state, scope]);
}

const Item = memo(function Item({ spec, scope }: { spec: Repeat; scope: Scope }) {
  return (
    <div className="item" ref={useStated(spec.state, scope)}>
      <Element spec={spec.as} scope={scope} />
    </div>
  );
});

const wayOf = (across: Repeat["across"]) =>
  across === "all" || across === "auto" || across === undefined ? across : "count";

/** The same element for each item of a list: below each other, side by side, or on one line. */
export function RepeatElement({ spec, scope }: { spec: Repeat; scope: Scope }) {
  const { across, fill, aligned } = spec;
  const start = useMemo(
    () => (node: HTMLDivElement) => {
      const { gap, wide, across } = spec;
      const put = (name: string, size: number | undefined) =>
        size === undefined ? node.style.removeProperty(name) : node.style.setProperty(name, `${size}px`);
      put("--gap", gap);
      const isNamed = typeof wide === "string";
      if (!isNamed) put("--wide", wide);
      if (wayOf(across) !== "count" && !isNamed) return () => {};
      const readWide = isNamed ? scope.raw(wide) : undefined;
      let wideHad: number | undefined;
      const read = typeof across === "string" ? scope.value(across) : undefined;
      let had: number | undefined;
      return scope.add((look) => {
        if (readWide) {
          const now = within(readWide(look).value, 8, 1000);
          put("--wide", now);
          if (wideHad !== undefined && wideHad !== now) scope.reshaped();
          wideHad = now;
        }
        if (wayOf(across) !== "count") return;
        const count = Math.min(Math.max(Math.round(Number(read ? read(look).value : across)) || 1, 1), 24);
        node.style.setProperty("--across", String(count));
        if (had !== undefined && had !== count) scope.reshaped();
        had = count;
      });
    },
    [spec, scope],
  );
  const rest = {
    "data-across": wayOf(across),
    "data-fill": fill ? "" : undefined,
    "data-aligned": fill && aligned ? "" : undefined,
  };
  return (
    <List name={spec.repeat} spec={spec} scope={scope} kind="repeat" start={start} rest={rest}>
      {(own, key) => <Item key={key} spec={spec} scope={own} />}
    </List>
  );
}
