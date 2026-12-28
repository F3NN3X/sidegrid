import { memo, useMemo } from "react";
import type { Repeat } from "../../../formats/types";
import { Element } from "../../element";
import { roomOf } from "../../fit/rows";
import type { Scope } from "../../scope";
import { within } from "../../theme/paint";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { switchOf } from "../sound/given";
import { Line } from "../text/text";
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

/** How far along the items a number lies, in items. `starts` are the numbers of the items, which go up. */
export function placeOf(at: number, starts: number[]): number | undefined {
  const i = starts.findLastIndex((start) => start <= at);
  if (i < 0) return undefined;
  const wide = (starts[i + 1] ?? 2 * starts[i] - (starts[i - 1] ?? starts[i] - 1)) - starts[i];
  return i + Math.min((at - starts[i]) / (wide || 1), 1);
}

/** The level lines, over the items and out of their way. */
function Lines({ spec, along, lines, scope }: { spec: Repeat; along: string; lines: Lined; scope: Scope }) {
  const ref = useMemo(
    () =>
      scope.write((node: HTMLDivElement) => {
        const starts = scope.field(spec.repeat, along);
        const reads = lines.map(({ at, per, if: when }) => ({
          at: typeof at === "string" ? scope.raw(at) : () => ({ value: at }),
          per,
          holds: when === undefined ? () => true : scope.condition(when),
        }));
        return (look) => {
          const all = starts(look).map(({ value }) => Number(value));
          // Of a list with more than there is room for only the first are there.
          const shown = Math.min(all.length, roomOf(node.closest(".list") as Element));
          reads.forEach(({ at, per, holds }, i) => {
            const value = Number(at(look).value ?? Number.NaN);
            const along = holds(look) ? placeOf(per === undefined ? value : per / value, all) : undefined;
            const place = along === undefined || along > shown ? undefined : along / shown;
            const line = node.children[i] as HTMLElement;
            mark(line, "data-there", place === undefined ? undefined : place > 0.6 ? "late" : "");
            if (place !== undefined) line.style.setProperty("--at", place.toFixed(4));
          });
        };
      }),
    [spec, along, lines, scope],
  );
  return (
    <div className="levels" ref={ref}>
      {lines.map(({ at, label, role = "dim" }, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: they never change.
        <span key={`${at} ${i}`} data-role={role}>
          {label && <Line part="label" template={label} size="XS" scope={scope} />}
        </span>
      ))}
    </div>
  );
}
type Lined = NonNullable<Repeat["lines"]>;

const wayOf = (across: Repeat["across"]) =>
  across === "all" || across === "auto" || across === undefined ? across : "count";

/** The same element for each item of a list: below each other, side by side, or on one line. */
export function RepeatElement({ spec, scope }: { spec: Repeat; scope: Scope }) {
  const { across, even, fill, aligned, along, lines } = spec;
  const start = useMemo(
    () => (node: HTMLDivElement) => {
      const { gap, wide, across, foot } = spec;
      const put = (name: string, size: number | undefined) =>
        size === undefined ? node.style.removeProperty(name) : node.style.setProperty(name, `${size}px`);
      const readGap = typeof gap === "string" ? scope.raw(gap) : undefined;
      if (typeof gap !== "string") put("--gap", gap);
      let gapHad: number | undefined;
      const readsGap = (look: Look) => {
        if (!readGap) return;
        const now = within(readGap(look).value, 0, 40);
        put("--gap", now);
        if (gapHad !== undefined && gapHad !== now) scope.reshaped();
        gapHad = now;
      };
      const isNamed = typeof wide === "string";
      if (!isNamed) put("--wide", wide);
      if (foot !== undefined && across === undefined) {
        const isTurned = switchOf(scope, foot);
        return scope.add((look) => {
          readsGap(look);
          if (mark(node, "data-foot", isTurned(look) ? "" : undefined)) scope.reshaped();
        });
      }
      if (wayOf(across) !== "count" && !isNamed && !readGap) return () => {};
      const readWide = isNamed ? scope.raw(wide) : undefined;
      let wideHad: number | undefined;
      const read = typeof across === "string" ? scope.value(across) : undefined;
      let had: number | undefined;
      return scope.add((look) => {
        readsGap(look);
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
    "data-even": even ? "" : undefined,
    "data-fill": fill ? "" : undefined,
    "data-aligned": fill && aligned ? "" : undefined,
  };
  const head = along && lines && across === "all" && <Lines spec={spec} along={along} lines={lines} scope={scope} />;
  return (
    <List name={spec.repeat} spec={spec} scope={scope} kind="repeat" head={head} start={start} rest={rest}>
      {(own, key) => <Item key={key} spec={spec} scope={own} />}
    </List>
  );
}
