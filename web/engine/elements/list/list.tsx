import { type ReactNode, type RefObject, useId, useLayoutEffect, useMemo, useRef } from "react";
import type { ElementCommon, ElementList } from "../../../formats/types";
import { isMiscounted, itemsOf, partsOf, roomOf, turnRows } from "../../fit/rows";
import { useRead } from "../../read";
import type { Scope } from "../../scope";
import { UNKNOWN } from "../../values/format";
import { type Listed, Rows } from "../../values/rows";
import { common } from "../common";
import { Line } from "../text/text";

/** Seconds until the next ones, when nobody says. */
const EVERY = 10;
/** The servers a card shows, each as an item. They come with the cards that show several. */
const SEVERAL = "connections";

const isSame = (a: Listed, b: Listed) => JSON.stringify(a) === JSON.stringify(b);

/** A list as it is now. It is another one only when rows come, go or change places. */
export function useListed(name: string, spec: ElementList, scope: Scope): { rows: Rows; listed: Listed } {
  const id = useId();
  const rows = useMemo(() => new Rows(name, spec, scope, id), [name, spec, scope, id]);
  return { rows, listed: useRead(scope, rows.read, isSame) };
}

/** Finds the sizes again when rows came or went, unless there is no room for all of them anyway. */
function useRoom(listed: Listed, scope: Scope) {
  const list = useRef<HTMLDivElement>(null);
  const before = useRef<number>(undefined);
  const drawn = listed.keys.length;
  // biome-ignore lint/correctness/useExhaustiveDependencies: another order puts other rows in the place of those that are seen.
  useLayoutEffect(() => {
    const room = roomOf(list.current as HTMLDivElement);
    const had = before.current;
    before.current = drawn;
    if (had === undefined || (drawn !== had && drawn <= room)) scope.reshaped();
    // Others in the place of those that were hidden can have room now.
    else if (room !== Number.POSITIVE_INFINITY) scope.recount();
    else scope.added();
  }, [listed, drawn, scope]);
  useCount(list, listed, scope);
  return list;
}

/** Counts the rows again, at the size they have, when a value made some of them higher or lower. */
function useCount(list: RefObject<HTMLDivElement | null>, listed: Listed, scope: Scope) {
  const reach = useRef(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: other rows are looked after then.
  useLayoutEffect(() => {
    const node = list.current as HTMLDivElement;
    if (node.getAttribute("data-overflow") === "scroll") return;
    const observer = new ResizeObserver(() => {
      const now = isMiscounted(node, reach.current);
      reach.current = now.isOff ? 0 : now.reach;
      // Before the next frame and not now: what it writes would have the observer called again and again in this one.
      if (now.isOff) requestAnimationFrame(scope.recount);
    });
    for (const one of [partsOf(node).body, ...itemsOf(node)]) observer.observe(one);
    return () => observer.disconnect();
  }, [list, listed, scope]);
}

interface Listing {
  name: string;
  spec: ElementCommon & ElementList;
  scope: Scope;
  /** What it looks like, for the sheet. */
  kind: "repeat" | "table";
  /** What stands above the rows. */
  head?: ReactNode;
  /**
   * What the box of the rows starts with. The same one each time, or it is started again. It always gives how to end it: a ref that gives
   * nothing is called with null when its node goes, and what it throws then no card can hold.
   */
  start: (node: HTMLDivElement) => () => void;
  rest: Record<string, string | undefined>;
  children: (scope: Scope, key: string) => ReactNode;
}

/** The rows of a list, each drawn once and then only changed or moved, with a line for those there is no room for. */
export function List({ name, spec, scope, kind, head, start, rest, children }: Listing) {
  const { rows, listed } = useListed(name, spec, scope);
  const list = useRoom(listed, scope);
  const overflow = scope.card.overflow ?? spec.overflow ?? "more";
  const { every = EVERY } = spec;
  const turns = overflow === "turn";
  const { clock } = scope.source;
  useLayoutEffect(() => {
    if (!turns) return;
    return clock.every(every * 1000, () => list.current && turnRows(list.current));
  }, [turns, every, clock, list]);
  const isEmpty = listed.keys.length === 0;
  return (
    <div
      className={`list ${kind}`}
      data-part="list"
      {...common(spec)}
      data-overflow={overflow}
      data-rows={listed.all}
      data-none={isEmpty ? "" : undefined}
      ref={list}
    >
      <div className="rows" {...rest} data-empty={isEmpty ? "" : undefined} ref={start}>
        {!isEmpty && head}
        {listed.keys.map((key) => children(rows.scope(key), key))}
      </div>
      {overflow === "more" && <span className="text more" data-part="label" data-size="XS" />}
      {isEmpty && <Empty name={name} text={spec.empty} isKnown={listed.isKnown} scope={scope} />}
    </div>
  );
}

function Empty({ name, text, isKnown, scope }: { name: string; text?: string; isKnown: boolean; scope: Scope }) {
  const later = name === SEVERAL ? "Several connections on one card come later." : undefined;
  return <Line part="label" template={later ?? text ?? (isKnown ? "Nothing to show" : UNKNOWN)} scope={scope} />;
}
