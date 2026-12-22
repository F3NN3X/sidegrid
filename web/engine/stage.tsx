// Draws a page of a screen, the same on a display, in the studio and in a preview. It lives in a shadow root of its own: no style from
// outside reaches in, and none gets out.
import { Component, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Page, Screen, Widget } from "../formats/types";
import { Card, Place } from "./card";
import type { Now } from "./effects/effects";
import { Loads } from "./effects/loads";
import { useEffects } from "./effects/use";
import { Fitter } from "./fit/fit";
import { freeInside, freeRound, type Item, place, type Size } from "./grid/place";
import { whyGone } from "./missing";
import { own as ownOf } from "./own";
import { useSame, useSames } from "./same";
import { type Dress, type Shared, WORN } from "./scope";
import { engineSheet } from "./sheet";
import type { Drawn, Source } from "./source";
import { Back, backOf, groundOf } from "./theme/back";
import type { Palette } from "./theme/colors";
import { type Dressable, type Dressables, Painter } from "./theme/painter";
import { cardSheet } from "./theme/sheet";
import type { Outfit } from "./theme/wardrobe";
import { useScene } from "./theme/worn";
import { Known } from "./values/known";
import type { Placed } from "./values/names";
import { together } from "./values/past";
import { Readers } from "./values/readers";
import type { Info } from "./values/reading";
import { Stats } from "./values/stats";

/** The root everything is drawn in, and how large it is. */
function useRoot() {
  const host = useRef<HTMLDivElement>(null);
  const [root, setRoot] = useState<ShadowRoot>();
  const [size, setSize] = useState<Size>();
  useLayoutEffect(() => {
    const node = host.current as HTMLDivElement;
    setRoot(node.shadowRoot ?? node.attachShadow({ mode: "open" }));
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

/** What a card is made from. Not where it lies, and not its colours: one that is only moved or painted is not built again. */
const placed = (card: Placed): Placed => {
  const { id, widget, connection, settings, values, hide, layout, title, icon, scale, overflow } = card;
  return { id, widget, connection, settings, values, hide, layout, title, icon, scale, overflow };
};

/** What there is to draw, each part of it the same object as before unless it says something else. */
function useParts({ own, known, units }: Drawn, items: Item[]) {
  const infos = useSames<Info>(() => known.map((value) => [value.id, value]), known);
  const values = useSame(own.values);
  return {
    units: useSame(units),
    known: useMemo(() => new Known(infos, values), [infos, values]),
    widgets: useSames(() => Object.entries(own.widgets as Record<string, Widget>), own),
    cards: useSames(() => items.map(({ card }) => [card.id, placed(card)]), items),
    boxes: useSames(() => items.map(({ card, box }) => [card.id, box]), items),
  };
}

/** What a theme that draws on the cards has to know of them: their names, how near they are to each other, and their own colours. */
function dressablesOf(
  items: Item[],
  widgets: Record<string, Widget>,
  dress: Dressed,
  page: Size = NO_SIZE,
): Dressables {
  const boxes = items.map(({ box }) => box);
  const free = freeRound(boxes, page);
  const cards = items.map(({ card }, i): [string, Dressable] => {
    const name = card.title || ownOf(widgets, card.widget ?? "")?.title || "";
    return [card.id, { name, free: free[i], palette: dress.palettes.get(card.id) }];
  });
  return { cards: new Map(cards), inside: freeInside(boxes, page), page };
}
const NO_SIZE: Size = { width: 0, height: 0 };

type Dressed = ReturnType<typeof useDress>;

/** The sheet of each card that has something of its own beside the theme's, by its number, and all of those. */
function useDress(items: Item[], { screen, shown }: { screen?: Screen; shown?: Page }, outfit: Outfit | undefined) {
  return useMemo(() => {
    const [dresses, sheets] = [new Map<string, number>(), new Set<CSSStyleSheet>()];
    const [said, palettes]: [string[], Map<string, Palette>] = [[], new Map()];
    if (!outfit) return { dresses, sheets, said, palettes };
    const ground = groundOf(backOf(screen, shown), outfit.whole);
    for (const { card } of items) {
      const { id, colors, surface, opacity = screen?.cards?.opacity } = card;
      try {
        const made = cardSheet({ ...outfit, ground }, { colors, surface, opacity });
        if (!made) continue;
        dresses.set(id, made.id);
        sheets.add(made.sheet);
        if (made.palette) palettes.set(id, made.palette);
        said.push(
          ...made.lost.map((name) => `The colour ${name} of the card ${id} isn't known here, so it is the theme's.`),
        );
      } catch (error) {
        // The others go on.
        said.push(`The card ${id} is as the theme has it, since its own look can't be drawn: ${error}`);
      }
    }
    return { dresses, sheets, said, palettes };
  }, [items, screen, shown, outfit]);
}

/** A place for each card, and an empty one for each that was there before these and isn't any more, until the next ones come. */
function usePlaces(items: Item[]): { id: string; item?: Item }[] {
  const last = useRef<string[]>([]);
  return useMemo(() => {
    const [before, now] = [last.current, items.map((item) => ({ id: item.card.id, item }))];
    last.current = now.map(({ id }) => id);
    const left = before.filter((id) => !last.current.includes(id));
    return [...now, ...left.map((id) => ({ id }))];
  }, [items]);
}

/** What all cards of a stage share, once its readers are there. */
function useShared(
  source: Source,
  readers: Readers | undefined,
  { fitter, loads }: Pick<Shared, "fitter" | "loads">,
): Shared | undefined {
  return useMemo(() => {
    if (!readers) return undefined;
    const history = together((...asked) => source.history(...asked));
    const stats = new Stats(history, (key) => readers.changed(key));
    const dress: Dress = {};
    return { source, history, stats, readers, fitter, loads, dress };
  }, [source, readers, fitter, loads]);
}

/** Puts the theme on: one sheet that all cards share, and those of the cards that differ. No card is built again for it. */
function useTheme(
  root: ShadowRoot | undefined,
  outfit: Outfit | undefined,
  { sheets: own, said }: { sheets: Set<CSSStyleSheet>; said: string[] },
  { shared, all, worn }: { shared?: Shared; all: Dressables; worn?: (outfit: Outfit) => void },
) {
  // What is drawn for the first time now reads it before the page is laid out.
  if (shared) shared.dress.outfit = outfit;
  const painter = useMemo(() => root && new Painter(root), [root]);
  useEffect(() => () => painter?.close(), [painter]);
  useLayoutEffect(() => {
    if (!root || !outfit || !shared) return;
    root.adoptedStyleSheets = [engineSheet(), outfit.sheet, ...own];
    // First what the elements draw, since a drawing says where its texts stand, and then the sizes.
    shared.readers.changed(WORN);
    shared.fitter.wears(outfit.shape);
  }, [root, outfit, own, shared]);
  useLayoutEffect(() => {
    if (outfit) painter?.wear(outfit, all);
  }, [painter, outfit, all]);
  useEffect(() => {
    if (!outfit) return;
    const lines = [...outfit.said, ...said];
    for (const line of lines) console.info(`${outfit.use}: ${line}`);
    worn?.({ ...outfit, said: lines });
  }, [outfit, said, worn]);
  return painter;
}

interface Given {
  source: Source;
  /** Another object only when something of it is another. */
  drawn: Drawn;
  /** The id of the page to show: the first one until somebody says which. */
  page?: string;
  /** Hears what the page wears each time that is something else, and what of it isn't as somebody wanted it. */
  worn?: (outfit: Outfit) => void;
  /** The alert that is shown, for the effects. */
  alert?: Now["alert"];
}
const NOTHING: Item[] = [];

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
        This page can't be drawn.
      </div>
    );
  }
}

function Whole({ source, drawn: asked, page, worn, alert }: Given) {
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
  const loads = useMemo(() => new Loads(), []);
  const shared = useShared(source, readers, { fitter, loads });

  const scene = useScene(source, asked, page);
  const { drawn, shown, outfit } = scene ?? { drawn: asked };
  const { own } = drawn;
  const { screen } = own;
  const items = useMemo(() => (screen && shown && size ? place(screen, shown, size) : NOTHING), [screen, shown, size]);
  const { cards, boxes, widgets, units, known } = useParts(drawn, items);
  const dress = useDress(items, { screen, shown }, outfit);
  const places = usePlaces(items);
  const all = useMemo(
    () => dressablesOf(items, own.widgets as Record<string, Widget>, dress, size),
    [items, own.widgets, dress, size],
  );
  painter.current = useTheme(root, outfit, dress, { shared, all, worn });
  const slot = useEffects({ source, own, page: shown?.id, outfit, items, size, loads, alert });
  // Dealt out one after the other.
  const variants = outfit?.whole.styles.get("card")?.vary?.length;

  const draw = ({ card: { id, widget: name, surface }, floats }: Item, i: number) => {
    const [card, box] = [cards.get(id), boxes.get(id)];
    // A pinned rail has its room already, and is drawn later.
    if (!name || !card || !box || !shared) return null;
    const given = {
      card,
      box,
      dress: dress.dresses.get(id),
      vary: variants && i % variants,
      floats,
      surface: surface === "theme" ? undefined : surface,
      units,
      known,
      shared,
      widget: widgets.get(name),
      gone: whyGone(name, own),
    };
    return <Card {...given} />;
  };
  return (
    <div ref={host} className="host">
      {root &&
        shared &&
        createPortal(
          <div className="stage" data-page={shown?.id}>
            {readers && <Back source={source} readers={readers} outfit={outfit} back={backOf(screen, shown)} />}
            <div className="frame" data-part="screen" />
            <div className="effects" ref={slot} />
            {places.map(({ id, item }, i) => (
              <Place key={id}>{item && draw(item, i)}</Place>
            ))}
          </div>,
          root,
        )}
    </div>
  );
}
