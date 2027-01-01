// More about one item of a list. It opens in the card when it can be read there, and otherwise over the page. A widget's own rule can open
// it too.
import { type ReactNode, useCallback, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Details as Spec } from "../../formats/types";
import type { Deed } from "../actions/key";
import { useListed } from "../elements/list/list";
import { Line } from "../elements/text/text";
import type { Answer } from "../fit/card";
import type { Fitter } from "../fit/fit";
import { useRead } from "../read";
import type { Read, Scope } from "../scope";
import { safe } from "../values/names";
import { Rows } from "../values/rows";
import { Head, Panel } from "./panel";

interface Room {
  width: number;
  height: number;
}
interface Given {
  spec: Spec;
  scope: Scope;
  fitter: Fitter;
  /** The card's own room, and what decides a size there. */
  box: Room;
  of: string;
  /** A rail is too narrow to read more in: it opens over the page, and stays there until it is closed. */
  isOnRail: boolean;
  /** Has the card's own content step back while this is in its place. */
  covers: (isCovered: boolean) => void;
  draw: (scope: Scope) => ReactNode;
}

/** The line at the top, in px, and the most a panel over the page takes of it. */
const HEAD = 44;
const [WIDE, HIGH, SHARE] = [720, 440, 0.86];
/** Smaller than this it is read more easily over the page. */
const LEAST = 0.75;
/** Seconds one that a rule opened stays. */
const STAYS = 20;

/** The one that is open can be anywhere in the list. */
const ALL = { limit: Number.POSITIVE_INFINITY };
const idOf = ({ open }: Spec) => open.replace(/^my\./, "");

/** Opens the details from a rail, where nothing in the card is large enough to be touched by itself: at the first there is. */
export function useOpens(spec: Spec | undefined, scope: Scope, isOnRail: boolean): (() => Deed) | undefined {
  const name = useId();
  return useMemo(() => {
    if (!spec || !isOnRail) return undefined;
    const run = async () => {
      const [first] = scope.now(new Rows(spec.from, ALL, scope, name).read).keys;
      if (first !== undefined) scope.remember(idOf(spec), first);
      return { isDone: true };
    };
    return () => ({ run });
  }, [spec, scope, isOnRail, name]);
}

export function Details(given: Given) {
  const { spec, scope } = given;
  const id = idOf(spec);
  const read = useMemo<Read<string>>(
    () => (look) => {
      const now = scope.names.get(`my.${id}`, look);
      return typeof now === "string" || typeof now === "number" ? String(now) : "";
    },
    [scope, id],
  );
  const open = useRead(scope, read);
  const rules = spec.opens?.filter((one) => scope.card.opens?.[one.id] !== false) ?? [];
  return (
    <>
      {rules.length > 0 && <Rules {...given} />}
      {open !== "" && <One key={open} {...given} open={open} />}
    </>
  );
}

/** Opens each item that a rule starts to hold for. What was so when the page came opens nothing. */
function Rules({ spec, scope }: Given) {
  const name = useId();
  useLayoutEffect(() => {
    const { opened, fingers, card } = scope;
    const [id, rows] = [idOf(spec), new Rows(spec.from, ALL, scope, name)];
    const rules = spec.opens?.filter((one) => card.opens?.[one.id] !== false) ?? [];
    let had: Map<string, boolean> | undefined;
    // What it had is from the last time the page was shown.
    let wasKept = false;
    const reads = new Map<string, Read<boolean>[]>();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = scope.add((look) => {
      const { keys, isKnown } = rows.read(look);
      if (!isKnown) return;
      const now = new Map<string, boolean>();
      const starts: { key: string; rule: (typeof rules)[number]; what: string }[] = [];
      for (const key of keys) {
        const row = rows.scope(key);
        const all = reads.get(key) ?? rules.map(({ when }) => row.condition(when));
        reads.set(key, all);
        for (const [i, rule] of rules.entries()) {
          const what = `${card.id} ${rule.id} ${key}`;
          const isSo = all[i](look);
          now.set(what, isSo);
          if (isSo && had && !wasKept && !had.get(what)) starts.push({ key, rule, what });
        }
      }
      for (const key of reads.keys()) if (!keys.includes(key)) reads.delete(key);
      had = now;
      wasKept = look.isKept?.() === true;
      const first = starts.find(({ what }) => opened.mayOpen(what, performance.now()));
      if (!first) return;
      clearTimeout(timer);
      queueMicrotask(() => scope.remember(id, first.key));
      timer = setTimeout(
        () => scope.now(scope.raw(`my.${id}`)).value === first.key && scope.remember(id, ""),
        (first.rule.seconds ?? STAYS) * 1000,
      );
    });
    // Whoever touches it reads it, and closes it when they are through.
    const deaf = fingers.hear((path) => {
      if (path.some((one) => one instanceof HTMLElement && (one.dataset.of ?? one.dataset.card) === card.id))
        clearTimeout(timer);
    });
    return () => {
      stop();
      deaf();
      clearTimeout(timer);
    };
  }, [spec, scope, name]);
  return null;
}

/** Where each had no room in its card, by what it is and how large the card is. */
const roomless = new Set<string>();

function One({ spec, scope, fitter, box, of, isOnRail, covers, draw, open }: Given & { open: string }) {
  const id = idOf(spec);
  const body = useRef<HTMLDivElement>(null);
  const { rows, listed } = useListed(spec.from, ALL, scope);
  const found = listed.keys.find((one) => one === open) ?? listed.keys.find((one) => safe(one) === safe(open));
  // From a rail nobody chose this item, so what is open stays when the item goes, or when nothing is known for a moment.
  const had = useRef(found);
  if (found !== undefined) had.current = found;
  const key = found ?? (isOnRail ? had.current : undefined);
  const place = `${of} ${box.width} ${box.height}`;
  const [isOver, setOver] = useState(() => isOnRail || box.height < HEAD * 3 || roomless.has(place));
  const close = useCallback(() => scope.remember(id, ""), [scope, id]);
  const isThere = key !== undefined;
  useLayoutEffect(() => (isThere ? scope.opened.take(close) : undefined), [scope, close, isThere]);
  const own = useMemo(() => {
    if (key === undefined) return undefined;
    const ask = (what: "size" | "again" | "rows") => () => body.current && fitter.ask(body.current, what);
    return rows
      .scope(key)
      .to({ reshaped: ask("size"), learnt: ask("size"), added: ask("again"), recount: ask("rows"), means: () => {} });
  }, [rows, key, fitter]);
  const { host } = scope.opened;
  const [wide, high] = [host?.clientWidth ?? 0, host?.clientHeight ?? 0];
  const size = { width: Math.min(wide * SHARE, WIDE), height: Math.min(high * SHARE, HIGH) };
  const { width, height } = isOver ? size : box;
  useLayoutEffect(() => {
    if (!body.current || !own) return;
    const found = ({ isTooSmall, size, gone }: Answer) => {
      if (isOver) return;
      if (!isTooSmall && size >= LEAST && gone.length === 0) return covers(true);
      roomless.add(place);
      setOver(true);
    };
    const leave = fitter.take(body.current, { of: `details ${of}`, width, height: height - HEAD, scale: 1 }, found);
    return () => {
      leave();
      covers(false);
    };
  }, [own, fitter, of, place, isOver, width, height, covers]);
  // What isn't touched on it isn't a touch on the card under it.
  const { fingers } = scope;
  const shield = useCallback(
    (node: HTMLElement | null) => (node ? fingers.add(node, { start: () => undefined }) : undefined),
    [fingers],
  );
  if (!own) return null;
  const title = <Line part="title" template={spec.title} scope={own} />;
  const inside = (
    <div className="body" ref={body}>
      {draw(own)}
      <p className="too-small">Too small</p>
    </div>
  );
  if (isOver)
    return (
      <Panel title={title} name="Details" close={close} scope={own} size={size}>
        {inside}
      </Panel>
    );
  return (
    <div className="details" role="dialog" aria-label="Details" ref={shield}>
      <Head title={title} close={close} scope={own} />
      {inside}
    </div>
  );
}
