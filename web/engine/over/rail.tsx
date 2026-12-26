// The rail: a key for each page and keys of its own, on a surface like a card's. The widgets on it are cards like all others (grid/place.ts).
import { type CSSProperties, memo, type ReactNode, useLayoutEffect, useMemo, useRef } from "react";
import type { Actions, AnyIcon, Condition, Pinned, RailItem, RailKey, RailPages, RailStyle } from "../../formats/types";
import { useTouched } from "../actions/use";
import type { Box, Item } from "../grid/place";
import { isDown, type Spot } from "../grid/rail";
import { Mark } from "../icons/mark";
import type { Scope } from "../scope";
import type { Palette } from "../theme/colors";
import type { Outfit } from "../theme/wardrobe";
import { mark } from "../write";
import { type KeyLook, keyLook, sizesOf } from "./rail-look";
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
  /** It is the one of the page that is shown ("page"), or of the page that one is under ("true"). */
  current?: "page" | "true";
  /** How that is marked, when it isn't as the theme has it. */
  marked?: RailStyle["current"];
  own: KeyLook;
  /** It is half as wide as the others. */
  isHalf?: boolean;
  box: CSSProperties;
  scope: Scope;
}

function Key(given: KeyProps) {
  const { name, icon, look, badge, current, marked, own, isHalf, box, scope } = given;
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
      data-state={current && !marked ? "current" : undefined}
      data-marked={current && marked}
      data-half={isHalf ? "" : undefined}
      data-box={own.box}
      aria-current={current}
      aria-label={name}
      aria-disabled={touched ? undefined : true}
      style={{ ...own.style, ...box }}
      ref={touched?.ref}
    >
      <span className="face" data-shape={shape} data-plate={plate} data-tint={tint ? "" : undefined}>
        <Mark icon={icon} name={name} scope={scope} />
      </span>
      {labels && <span className="name">{name}</span>}
      {current && marked === "line" && <i className="side" />}
      {badge !== undefined && <Badge when={badge} scope={scope} />}
    </div>
  );
}

interface KeyOfProps {
  spot: Spot;
  page?: string;
  marked?: RailStyle["current"];
  look: KeyLook;
  scope: Scope;
  box: CSSProperties;
}

function KeyOf({ spot, page, marked, look: ownLook, scope, box }: KeyOfProps) {
  const own = spot.page?.id;
  const opens = useMemo(() => (own === undefined ? undefined : { page: own }), [own]);
  const { item } = spot;
  if (spot.page) {
    const { id, title, icon, badge } = spot.page;
    const current: KeyProps["current"] = spot.isShown ? (id === page ? "page" : "true") : undefined;
    const about = { icon, badge, box, scope, current, marked, own: ownLook };
    const look = item as RailPages;
    // In the accent all of them would be marked.
    return <Key {...about} tap={opens} name={title} look={marked === "color" ? { ...look, tint: undefined } : look} />;
  }
  if (!("title" in item)) return null;
  const { title, icon, badge } = item;
  return (
    <Key
      {...{ icon, badge, box, scope, own: ownLook }}
      isHalf={item.half}
      name={title}
      look={item}
      tap={item.tap}
      hold={item.hold}
    />
  );
}

interface Given extends Reads {
  item: Item & { spots: Spot[] };
  /** The page that is shown. */
  page?: string;
  dress?: number;
  vary?: number;
  /** What the page wears, and the colours of this rail when it has its own. */
  outfit?: Outfit;
  palette?: Palette;
}

/** What it is called when nobody gave it a name: with two of them, each says which one it is. */
function called(rail: readonly RailItem[] = []): string {
  const pages = rail.find((one): one is RailPages => "pages" in one);
  if (!pages) return "Keys";
  return pages.which === "together" ? "Pages that belong together" : "Pages";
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
    const key = node?.querySelector<HTMLElement>("[aria-current]");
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

export function Rail({ item: { card, box, floats, spots }, page, dress, vary, outfit, palette, ...reads }: Given) {
  const scope = useOwnScope(card.id, reads);
  const { surface } = card;
  const { edge, name, rail, style } = card as Pinned;
  const [plain, shown] = useMemo(
    () => [false, true].map((isMarked) => keyLook(style, outfit, { isMarked, palette })),
    [style, outfit, palette],
  );
  const isAlong = isDown({ edge }, box);
  const window = spots.find(({ within }) => within)?.within;
  const keyOf = (spot: Spot) => {
    const { width, height } = spot.box;
    // How large its icon can be.
    const own = { ...inside(spot.box, spot.within ?? box), "--short": `${Math.min(width, height)}px` };
    const look = spot.isShown ? shown : plain;
    return <KeyOf key={spot.id} {...{ spot, page, look, scope }} marked={style?.current} box={own as CSSProperties} />;
  };
  // In the order in which they stand there: a keyboard goes through them so.
  const first = spots.findIndex(({ within }) => within);
  const [before, after] = [spots.slice(0, Math.max(first, 0)), spots.filter(({ within }, i) => !within && i > first)];
  return (
    <nav
      className="rail"
      aria-label={name ?? called(rail)}
      data-part="card"
      data-rail={card.id}
      data-floats={floats ? "" : undefined}
      data-down={isAlong ? "" : undefined}
      data-edge={edge}
      data-current={style?.current}
      data-dress={dress}
      data-vary={vary}
      data-surface={surface === "theme" ? undefined : surface}
      style={{ ...box, ...sizesOf(style) }}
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
