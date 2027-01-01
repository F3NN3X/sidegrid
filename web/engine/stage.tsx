// Draws a page of a screen, the same on a display, in the studio and in a preview. It lives in a shadow root of its own: no style from
// outside reaches in, and none gets out.
import {
  Component,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import type {
  Gestures as GivenGestures,
  Page,
  Pinned,
  TouchTuning,
  Widget,
  WireLit,
  WireLiveAsk,
} from "../formats/types";
import { Fingers, type Holds } from "./actions/fingers";
import { tuningOf } from "./actions/strokes";
import { Card, Place } from "./card";
import { Loads } from "./effects/loads";
import { useEffects } from "./effects/use";
import { Fitter } from "./fit/fit";
import { keepsPace } from "./frames";
import { useAway } from "./grid/away";
import { comeIn } from "./grid/come";
import { area, drawersOn, type Item, islandOn, islandSize, place, type Size, scaleOn } from "./grid/place";
import { whyGone, whyNoScript } from "./missing";
import { Gestures } from "./over/gestures";
import { Lit } from "./over/lit";
import { Opened } from "./over/opened";
import { Over, type Says } from "./over/over";
import { Panels } from "./over/panels";
import { Rail } from "./over/rail";
import { Shrink } from "./over/shrink";
import { useSwipe } from "./over/swipe";
import { Wide } from "./over/wide";
import { own as ownOf } from "./own";
import { useKnown, useParts, usePlaces } from "./parts";
import type { Dress, Shared } from "./scope";
import { Scripts } from "./scripts/scripts";
import { Behind, Dark } from "./seen";
import type { Drawn, Source } from "./source";
import { Back, backOf } from "./theme/back";
import { relight } from "./theme/blink";
import { dressablesOf, useDress, useTheme } from "./theme/dress";
import type { Tones } from "./theme/ground";
import { takes } from "./theme/look";
import type { Painter } from "./theme/painter";
import type { Outfit } from "./theme/wardrobe";
import { useScene } from "./theme/worn";
import { together } from "./values/past";
import { Readers } from "./values/readers";
import { Stats } from "./values/stats";
import { withSums } from "./values/sums";

/** The root everything is drawn in, and how large it is. */
function useRoot() {
  const host = useRef<HTMLDivElement>(null);
  const [root, setRoot] = useState<ShadowRoot>();
  const [size, setSize] = useState<Size>();
  useLayoutEffect(() => {
    const node = host.current as HTMLDivElement;
    const own = node.shadowRoot ?? node.attachShadow({ mode: "open" });
    keepsPace(own);
    setRoot(own);
    const observer = new ResizeObserver(() => {
      const [width, height] = [node.clientWidth, node.clientHeight];
      setSize((before) => (before?.width === width && before.height === height ? before : { width, height }));
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  return { host, root, size };
}

/** The readers of a stage, for as long as it is there. */
function useReaders(source: Source): Readers | undefined {
  const [readers, setReaders] = useState<Readers>();
  useEffect(() => {
    const made = new Readers(source.values, source.clock);
    setReaders(made);
    return () => {
      setReaders(undefined);
      made.close();
    };
  }, [source]);
  return readers;
}

/** What all cards of a stage share, once its readers are there. */
function useShared(
  source: Source,
  readers: Readers | undefined,
  {
    fitter,
    loads,
    lit,
    scripts,
    fingers,
    opened,
    wide,
    sent,
  }: Pick<Shared, "fitter" | "loads" | "lit" | "scripts" | "fingers" | "opened" | "wide" | "sent">,
): Shared | undefined {
  return useMemo(() => {
    if (!readers) return undefined;
    const history = withSums(together((...asked) => source.history(...asked)));
    const stats = new Stats(history, (key) => readers.changed(key));
    const dress: Dress = {};
    return { source, history, stats, readers, fitter, loads, lit, scripts, dress, fingers, opened, wide, sent };
  }, [source, readers, fitter, loads, lit, scripts, fingers, opened, wide, sent]);
}

interface Given {
  source: Source;
  /** Another object only when something of it is another. */
  drawn: Drawn;
  /** The id of the page to show: the first one until somebody says which. */
  page?: string;
  /** Hears what the page wears each time that is something else, and what of it isn't as somebody wanted it. */
  worn?: (outfit: Outfit) => void;
  /** What the server says is over the page, and which cards light up for it. */
  says?: Says & { lit?: WireLit[] };
  /** The display is dark: what moves stands still. */
  isDark?: boolean;
  /** Nobody can press anything now, such as on a display that dimmed: what is held is let go. */
  isShut?: boolean;
  /** Cards that wait for something are only there while it is so, as on a display. Left out: all are, as where a screen is made. */
  hides?: boolean;
  /** What lies over the page and takes a hold. The same object each time. */
  holds?: Holds;
}
const NOTHING: Item[] = [];
const NONE: WireLit[] = [];
const NO_PAGES: Page[] = [];
const NO_ASKS: WireLiveAsk[] = [];
const LOST = "Connection lost. Reconnect and try again.";
const NOWHERE = { top: 0, right: 0 };
const SILENT: Says & { lit?: WireLit[] } = {};
const LESS = "(prefers-reduced-motion: reduce)";

/** Has the cards of another page come in as its theme has it. Gives the ref of the stage. */
function useComing(
  page: string | undefined,
  pages: Page[],
  outfit: Outfit | undefined,
  isStill: boolean,
  done: () => void,
) {
  const stage = useRef<HTMLDivElement>(null);
  const last = useRef<string>(undefined);
  const stop = useRef(() => {});
  useLayoutEffect(() => {
    const before = last.current;
    last.current = page;
    if (page === before) return;
    stop.current();
    if (before === undefined || isStill || matchMedia(LESS).matches || document.hidden) return;
    const at = (id: string | undefined) => pages.findIndex((one) => one.id === id);
    const by = at(page) < at(before) ? -1 : 1;
    let isOver = false;
    stop.current = () => {
      isOver = true;
    };
    // First their sizes are found, which looks at the cards where they stand.
    queueMicrotask(() => {
      if (isOver || !stage.current) return;
      const cards = [...stage.current.querySelectorAll(".card:not([data-pinned])")];
      stop.current = comeIn(cards, outfit?.whole.motion.page, by, done);
    });
  });
  useEffect(() => () => stop.current(), []);
  return stage;
}

const madeOf = ({ source, drawn, page }: Given) => [source, drawn, page];

/** One that can't be drawn says so, and is tried again with the next screen or page: a display is never blank for good. */
export class Stage extends Component<Given, { error?: unknown; of: unknown[] }> {
  state: { error?: unknown; of: unknown[] } = { of: madeOf(this.props) };
  static getDerivedStateFromError = (error: unknown) => ({ error });
  static getDerivedStateFromProps(props: Given, { of }: { of: unknown[] }) {
    const now = madeOf(props);
    return now.every((one, i) => one === of[i]) ? null : { error: undefined, of: now };
  }
  componentDidCatch(error: unknown) {
    console.error("The page can't be drawn:", error);
  }
  render() {
    if (this.state.error === undefined) return <Whole {...this.props} />;
    return (
      <div className="host" style={{ display: "grid", placeContent: "center" }}>
        Can't show page. Check the screen in Studio.
      </div>
    );
  }
}

/** Has the fingers on the stage heard, and lets go of what they hold when nothing may be held any more. */
function useFingers(
  root: ShadowRoot | undefined,
  { source, fingers, opened }: Pick<Shared, "source" | "fingers" | "opened">,
  page: string,
  isShut: boolean,
) {
  useEffect(() => {
    if (!root) return;
    const { host } = root;
    const typed = (event: Event) => (event as KeyboardEvent).key === "Escape" && opened.close();
    host.addEventListener("keydown", typed);
    const ends = [fingers.on(host), source.onLost(() => fingers.letGo(LOST))];
    return () => {
      host.removeEventListener("keydown", typed);
      for (const end of ends) end();
    };
  }, [root, source, fingers, opened]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: with another page all that was open goes, whatever it was.
  useLayoutEffect(
    () => () => {
      fingers.letGo();
      opened.close();
    },
    [page, fingers, opened],
  );
  useLayoutEffect(() => {
    fingers.isShut = isShut;
    if (!isShut) return;
    fingers.letGo();
    opened.leave();
  }, [isShut, fingers, opened]);
}

/** Which card fills the display. Another page or screen ends it, and so does a display that dims, or a card that goes. */
function useWide(wide: Wide, screen: string | undefined, page: string | undefined, items: Item[], isShut: boolean) {
  const now = useSyncExternalStore(wide.listen, () => wide.now);
  const on = useMemo(() => {
    const all = items.filter(({ spots, isOnRail }) => !spots && !isOnRail);
    const idsOf = (some: Item[]) => new Set(some.map(({ card }) => card.id));
    return { screen, page, ids: idsOf(all), pinned: idsOf(all.filter(({ isPinned }) => isPinned)) };
  }, [screen, page, items]);
  const isLeft = now !== undefined && (now.of !== `${screen} ${page}` || isShut || !on.ids.has(now.id));
  useLayoutEffect(() => {
    wide.on = on;
    if (isLeft) wide.close();
  }, [wide, on, isLeft]);
  return isLeft ? undefined : now;
}

/** What the island takes at the top and at the right, in px. */
function besides({ own }: Drawn, page: Page, size: Size) {
  const { screen, display } = own;
  const island = screen && islandOn(screen, page, display);
  if (!island) return { top: 0, right: 0 };
  const all = area(screen, size);
  const { edge, thick, offset, px } = islandSize(island, all, scaleOn(screen, all));
  const takes = (thick + offset) * px;
  return { top: edge === "top" ? all.top + takes : 0, right: edge === "right" ? all.left + takes : 0 };
}
/** How far the way back is from the edge, in px. */
const EDGE = 12;

/** The page a finger gets to that swipes on, or back. One without an item in the rail is among them. */
function next(pages: Page[], page: string | undefined, by: 1 | -1): Page | undefined {
  const at = pages.findIndex(({ id }) => id === page);
  return at < 0 ? pages[0] : pages[at + by];
}

function Whole({ source, drawn: asked, page, worn, says = SILENT, isDark, isShut = isDark, hides, holds }: Given) {
  const { host, root, size } = useRoot();
  const readers = useReaders(source);
  const painter = useRef<Painter>(undefined);
  const fitter = useMemo(
    () =>
      new Fitter((runs) => {
        host.current?.setAttribute("data-fits", String(runs));
        painter.current?.moved();
      }),
    [host],
  );
  const [loads, lit, fingers] = useMemo(() => [new Loads(), new Lit(), new Fingers()], []);
  const opened = useMemo(() => new Opened(fingers), [fingers]);
  const wide = useMemo(() => new Wide(), []);
  const sent = useMemo<Shared["sent"]>(() => ({}), []);
  const scripts = useMemo(() => new Scripts(), []);
  useEffect(() => () => scripts.close(), [scripts]);
  const shared = useShared(source, readers, { fitter, loads, lit, scripts, fingers, opened, wide, sent });

  const scene = useScene(source, asked, page);
  const { drawn, shown, outfit } = scene ?? { drawn: asked };
  const { own } = drawn;
  const { screen, display } = own;
  const pages = screen?.pages ?? NO_PAGES;

  const grownNow = useSyncExternalStore(wide.listen, () => wide.now);
  const edges = screen && shown && !grownNow ? drawersOn(screen, shown, display) : [];
  const turn = (by: 1 | -1) => {
    const to = next(pages, shown?.id, by);
    if (to) void source.touch({ page: to.id });
    return to && placeOf(to.id);
  };
  /** The screen and the page: those of two screens can go by the same id. */
  const placeOf = (page: string | undefined) => `${own.name} ${page}`;
  const at = placeOf(shown?.id);
  const swipes = { turn, hasOne: display.dots === true };
  const open = useSwipe(root?.host ?? null, edges, swipes, at, fingers, grownNow !== undefined);
  useLayoutEffect(() => {
    fingers.tuning = tuningOf(display.touch as TouchTuning | undefined);
    fingers.holds = holds ?? {};
  }, [fingers, display, holds]);

  const gestures = display.gestures as GivenGestures | undefined;

  const whole = outfit?.whole;
  const known = useKnown(drawn);
  const away = useAway(pages, hides ? shown?.id : undefined, known, shared);
  const placed = useMemo(() => {
    if (!screen || !shown || !size) return NOTHING;
    const cutsCorners = (surface: Pinned["surface"]) => whole !== undefined && !takes(whole, surface).corners;
    return place(screen, shown, size, { display, widgets: own.widgets, open, cutsCorners, away });
  }, [screen, shown, size, display, own.widgets, open, whole, away]);
  const grown = useWide(wide, own.name, shown?.id, placed, isShut === true);
  const items = useMemo(() => {
    if (!grown || !size) return placed;
    const box = { left: 0, top: 0, ...size };
    return placed.map((item) => (item.card.id === grown.id ? { ...item, box, shape: undefined } : item));
  }, [placed, grown, size]);
  const { cards, boxes, widgets, units, sent: now } = useParts(drawn, items);
  // Before any card is drawn with it.
  Object.assign(sent, now);
  const [tones, setTones] = useState<Tones>();
  const dress = useDress(items, { screen, shown, tones }, outfit);
  const places = usePlaces(items);
  const all = useMemo(
    () => dressablesOf(items, own.widgets as Record<string, Widget>, dress, size),
    [items, own.widgets, dress, size],
  );
  painter.current = useTheme(root, outfit, dress, { shared, all, worn });
  const effects = { source, own, page: shown?.id, outfit, items, size, loads, scripts };
  const slot = useEffects({ ...effects, alert: says.alert, isDark });
  // Where a drawing has room, and where an effect finds the texts, was read while the cards moved: both look once more.
  const [, again] = useReducer((count: number) => count + 1, 0);
  const stands = useCallback(() => {
    painter.current?.moved();
    again();
  }, []);
  const isCalm = (display.effects ?? "all") !== "all";
  const isStill = isDark === true || isCalm;
  // biome-ignore lint/correctness/useExhaustiveDependencies: what blinks reads it from the stage, see blink.ts.
  useLayoutEffect(relight, [isStill]);
  const stage = useComing(shown?.id, pages, outfit, isStill, stands);
  useLayoutEffect(() => lit.show(says.lit ?? NONE), [lit, says.lit]);
  useLayoutEffect(() => opened.put(says.asks ?? NO_ASKS), [opened, says.asks]);
  useFingers(root, { source, fingers, opened }, at, isShut === true);

  // Dealt out one after the other. What is pinned has the same one on every page.
  const variants = outfit?.whole.styles.get("card")?.vary?.length;
  const first = items.findIndex(({ isPinned }) => isPinned);
  // In words and numbers, so that a card is only drawn again when one of them is another.
  const shapeOf = (id: string) => {
    const [pad, look] = [dress.pads.get(id), dress.looks.get(id)];
    return { pad: pad?.pad, lessWide: pad?.less.width, lessHigh: pad?.less.height, thick: look?.thick };
  };
  const draw = (item: Item, i: number) => {
    const { card, floats, isPinned, isOnRail, spots } = item;
    const { id, widget: name, surface } = card;
    const look = { dress: dress.dresses.get(id), vary: variants && (isPinned ? i - first : i) % variants };
    if (!shared) return null;
    const reads = { units, known, shared };
    if (spots) {
      const wears = { outfit, palette: dress.palettes.get(id) };
      return <Rail item={{ ...item, spots }} page={shown?.id} {...look} {...wears} {...reads} />;
    }
    const [made, box] = [cards.get(id), boxes.get(id)];
    if (!name || !made || !box) return null;
    const widget = widgets.get(name);
    const code = widget?.script && ownOf(own.scripts, name);
    const given = {
      ...look,
      ...reads,
      card: made,
      box,
      floats,
      isPinned,
      isOnRail,
      isWide: grown?.id === id,
      surface: surface === "theme" ? undefined : surface,
      ...shapeOf(id),
      widget,
      code,
      gone: whyGone(name, own) ?? (widget?.script && code === undefined ? whyNoScript(own.scripts) : undefined),
    };
    return (
      <Behind value={grown !== undefined && grown.id !== id}>
        <Card {...given} />
      </Behind>
    );
  };
  const { top, right } = grown && shown && size ? besides(drawn, shown, size) : NOWHERE;
  const way = { top: top + EDGE, right: right + EDGE };
  return (
    <div ref={host} className="host">
      {root &&
        shared &&
        createPortal(
          <Dark value={isDark === true}>
            <div
              className="stage"
              ref={stage}
              data-page={shown?.id}
              data-dark={isDark ? "" : undefined}
              data-calm={isCalm ? "" : undefined}
              data-sharp={display.blur === false ? "" : undefined}
              data-bare={display.cursor === false ? "" : undefined}
              data-smooth={display.smooth === true ? "" : undefined}
              data-jumps={display.glide === false ? "" : undefined}
              data-gestures={gestures ? "" : undefined}
              data-wide={grown ? "" : undefined}
            >
              {readers && (
                <Back {...{ source, readers, outfit, isStill: isCalm }} back={backOf(screen, shown)} told={setTones} />
              )}
              <div className="frame" data-part="screen" />
              <div className="effects" ref={slot} />
              {places.map(({ id, item }) => (
                <Place key={id}>{item && draw(item, items.indexOf(item))}</Place>
              ))}
              {grown && shown && size && <Shrink minutes={grown.minutes} {...way} {...{ units, known, shared }} />}
              <div
                className="panels"
                ref={(node) => {
                  opened.host = node;
                }}
              />
              {shown && <Panels {...{ units, known, shared }} />}
              {gestures && <Gestures given={gestures} {...{ units, known, shared }} />}
              {shown && size && <Over {...{ own, size, says, units, known, shared }} page={shown} />}
              <div
                className="words-of"
                ref={(node) => {
                  fingers.layer = node;
                }}
              />
            </div>
          </Dark>,
          root,
        )}
    </div>
  );
}
