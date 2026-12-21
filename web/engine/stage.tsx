// Draws a page of a screen, the same on a display, in the studio and in a preview. It lives in a shadow root of its own: no style from
// outside reaches in, and none gets out.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { ThemeChoice, Widget } from "../formats/types";
import { Card, type Dress, Place } from "./card";
import { Fitter } from "./fit/fit";
import { type Item, place } from "./grid/place";
import { whyGone } from "./missing";
import { useSame, useSames } from "./same";
import type { Shared } from "./scope";
import { engineSheet } from "./sheet";
import type { Drawn, Source } from "./source";
import { ownColors, sheetOf } from "./theme/classic";
import { Known } from "./values/known";
import type { Placed } from "./values/names";
import { together } from "./values/past";
import { Readers } from "./values/readers";
import type { Info } from "./values/reading";
import { Stats } from "./values/stats";

interface Size {
  width: number;
  height: number;
}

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

/** What each card has of its own beside the theme's, and the sheets for that. */
function useDress(items: Item[], theme: ThemeChoice | undefined) {
  const all = useMemo(
    () =>
      items.flatMap(({ card: { id, colors, opacity } }) => {
        const own = theme && colors && Object.keys(colors).length > 0 ? ownColors(theme, colors) : undefined;
        return [{ id, sheet: own?.sheet, dress: { opacity, colors: own?.id } }];
      }),
    [items, theme],
  );
  const dresses = useSames<Dress>(() => all.map(({ id, dress }) => [id, dress]), all);
  const sheets = useMemo(() => [...new Set(all.flatMap(({ sheet }) => sheet ?? []))], [all]);
  return { dresses, sheets };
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
function useShared(source: Source, readers: Readers | undefined, fitter: Fitter): Shared | undefined {
  return useMemo(() => {
    if (!readers) return undefined;
    const history = together((...asked) => source.history(...asked));
    return { source, history, stats: new Stats(history, (key) => readers.changed(key)), readers, fitter };
  }, [source, readers, fitter]);
}

/** Puts the theme's sheet on. Another theme has other sizes, but another palette of the same one doesn't. */
function useTheme(root: ShadowRoot | undefined, theme: ThemeChoice | undefined, own: CSSStyleSheet[], fitter: Fitter) {
  const sheet = useMemo(() => theme && sheetOf(theme), [theme]);
  const use = typeof theme === "object" ? theme.use : theme;
  useLayoutEffect(() => {
    if (root && sheet) root.adoptedStyleSheets = [engineSheet(), sheet, ...own];
  }, [root, sheet, own]);
  useLayoutEffect(() => fitter.wears(use ?? ""), [use, fitter]);
}

/**
 * `drawn` is another object only when something of it is another. `page` is the id of the page to show: the first one until somebody says
 * which.
 */
export function Stage({ source, drawn, page }: { source: Source; drawn: Drawn; page?: string }) {
  const { host, root, size } = useRoot();
  const readers = useReaders(source);
  const fitter = useMemo(() => new Fitter((runs) => host.current?.setAttribute("data-fits", String(runs))), [host]);
  const shared = useShared(source, readers, fitter);

  const { own } = drawn;
  const { screen } = own;
  const shown = screen?.pages.find((one) => one.id === page) ?? screen?.pages[0];
  const theme = shown?.theme ?? screen?.theme;
  const items = useMemo(() => (screen && shown && size ? place(screen, shown, size) : []), [screen, shown, size]);
  const { cards, boxes, widgets, units, known } = useParts(drawn, items);
  const { dresses, sheets } = useDress(items, theme);
  const places = usePlaces(items);
  useTheme(root, theme, sheets, fitter);

  const draw = ({ card: { id, widget: name }, floats }: Item) => {
    const [card, box, dress] = [cards.get(id), boxes.get(id), dresses.get(id)];
    // A pinned rail has its room already, and is drawn later.
    if (!name || !card || !box || !dress || !shared) return null;
    const given = {
      card,
      box,
      dress,
      floats,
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
            {places.map(({ id, item }) => (
              <Place key={id}>{item && draw(item)}</Place>
            ))}
          </div>,
          root,
        )}
    </div>
  );
}
