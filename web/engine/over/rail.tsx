// The rail: a key for each page and keys of its own, on a surface like a card's. The widgets on it are cards like all others (grid/place.ts).
import { type CSSProperties, memo, type ReactNode, useLayoutEffect, useMemo, useRef } from "react";
import type { Actions, AnyIcon, Condition, Pinned, RailKey, RailPages } from "../../formats/types";
import { useTouched } from "../actions/use";
import type { Box, Item } from "../grid/place";
import { isDown, type Spot } from "../grid/rail";
import { Mark } from "../icons/mark";
import type { Scope } from "../scope";
import { mark } from "../write";
import { type Reads, useOwnScope } from "./scope";

const Badge = memo(function Badge({ when, scope }: { when: Condition; scope: Scope }) {
  const start = (node: HTMLElement) => {
    const read = scope.condition(when);
    return (look: Parameters<typeof read>[0]) => {
      const isOn = read(look);
      mark(node, "data-on", isOn ? "" : undefined);
      // The key has a name of its own, and what is in it isn't read out.
      mark(node.parentElement as Element, "aria-description", isOn ? "Marked" : undefined);
    };
  };
  return <i className="badge" ref={scope.write(start)} />;
});

interface KeyProps {
  name: string;
  icon?: AnyIcon;
  look: Pick<RailPages & RailKey, "labels" | "shape" | "plate" | "tint">;
  badge?: Condition;
  tap?: Actions;
  hold?: Actions;
  isCurrent?: boolean;
  box: CSSProperties;
  scope: Scope;
}

function Key(given: KeyProps) {
  const { name, icon, look, badge, isCurrent, box, scope } = given;
  const { labels, shape, plate, tint } = look;
  const touched = useTouched(given, scope, name);
  return (
    // No <button>: a theme can draw on this, and those take nothing to draw in.
    // biome-ignore lint/a11y/useSemanticElements: see above.
    <div
      className="key"
      role="button"
      tabIndex={0}
      data-part="tab"
      data-state={isCurrent ? "current" : undefined}
      aria-current={isCurrent ? "page" : undefined}
      aria-label={name}
      aria-disabled={touched ? undefined : true}
      style={box}
      ref={touched?.ref}
    >
      <span className="face" data-shape={shape} data-plate={plate} data-tint={tint ? "" : undefined}>
        <Mark icon={icon} name={name} scope={scope} />
      </span>
      {labels && <span className="name">{name}</span>}
      {badge !== undefined && <Badge when={badge} scope={scope} />}
    </div>
  );
}

function KeyOf({ spot, page, scope, box }: { spot: Spot; page?: string; scope: Scope; box: CSSProperties }) {
  const own = spot.page?.id;
  const opens = useMemo(() => (own === undefined ? undefined : { page: own }), [own]);
  const { item } = spot;
  if (spot.page) {
    const { id, title, icon, badge } = spot.page;
    return (
      <Key {...{ icon, badge, box, scope }} tap={opens} name={title} look={item as RailPages} isCurrent={id === page} />
    );
  }
  if (!("title" in item)) return null;
  const { title, icon, badge } = item;
  return <Key {...{ icon, badge, box, scope }} name={title} look={item} tap={item.tap} hold={item.hold} />;
}

interface Given extends Reads {
  item: Item & { spots: Spot[] };
  /** The page that is shown. */
  page?: string;
  dress?: number;
  vary?: number;
}

/** The keys that have no room all at once. The one of the page that is shown always comes into sight. */
function Scrolled({
  box,
  isDown,
  page,
  children,
}: {
  box: CSSProperties;
  isDown: boolean;
  page?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page is another key.
  useLayoutEffect(() => {
    const node = ref.current;
    const key = node?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!node || !key) return;
    const middle = (from: number, long: number, room: number) => from - (room - long) / 2;
    node.scrollTo({
      top: middle(key.offsetTop, key.offsetHeight, node.clientHeight),
      left: middle(key.offsetLeft, key.offsetWidth, node.clientWidth),
    });
  }, [page]);
  return (
    <div className="scrolled" ref={ref} data-down={isDown ? "" : undefined} style={box}>
      {children}
    </div>
  );
}

/** The box as it lies in another one. */
const inside = ({ left, top, width, height }: Box, of: Box) => ({
  left: left - of.left,
  top: top - of.top,
  width,
  height,
});

export function Rail({ item: { card, box, floats, spots }, page, dress, vary, ...reads }: Given) {
  const scope = useOwnScope(card.id, reads);
  const { surface } = card;
  const { edge, name } = card as Pinned;
  const isAlong = isDown({ edge }, box);
  const window = spots.find(({ within }) => within)?.within;
  const keyOf = (spot: Spot) => {
    const { width, height } = spot.box;
    // How large its icon can be.
    const own = { ...inside(spot.box, spot.within ?? box), "--short": `${Math.min(width, height)}px` };
    return <KeyOf key={spot.id} spot={spot} page={page} scope={scope} box={own as CSSProperties} />;
  };
  // In the order in which they stand there: a keyboard goes through them so.
  const first = spots.findIndex(({ within }) => within);
  const [before, after] = [spots.slice(0, Math.max(first, 0)), spots.filter(({ within }, i) => !within && i > first)];
  return (
    <nav
      className="rail"
      aria-label={name ?? "Pages"}
      data-part="card"
      data-rail={card.id}
      data-floats={floats ? "" : undefined}
      data-down={isAlong ? "" : undefined}
      data-dress={dress}
      data-vary={vary}
      data-surface={surface === "theme" ? undefined : surface}
      style={box}
    >
      {before.map(keyOf)}
      {window && (
        <Scrolled box={inside(window, box)} isDown={isAlong} page={page}>
          {spots.filter(({ within }) => within).map(keyOf)}
        </Scrolled>
      )}
      {after.map(keyOf)}
    </nav>
  );
}
