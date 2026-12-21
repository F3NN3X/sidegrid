// Draws a page of a screen, the same on a display, in the studio and in a preview. It lives in a shadow root of its own: no style from
// outside reaches in, and none gets out.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { ThemeChoice, Widget } from "../formats/types";
import { Card } from "./card";
import { Fitter } from "./fit/fit";
import { type Item, place } from "./grid/place";
import { whyGone } from "./missing";
import { useSame, useSames } from "./same";
import type { Shared } from "./scope";
import { engineSheet } from "./sheet";
import type { Drawn, Source } from "./source";
import { sheetOf } from "./theme/classic";
import { Known } from "./values/known";
import type { Placed } from "./values/names";
import { together } from "./values/past";
import { Readers } from "./values/readers";
import type { Info } from "./values/reading";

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

/** What a card is made from. Not where it lies: one that is only moved is not built again. */
const placed = ({ id, widget, connection, settings, values, hide }: Placed): Placed => ({
  id,
  widget,
  connection,
  settings,
  values,
  hide,
});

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

/** Puts the theme's sheet on. Another theme has other sizes, but another palette of the same one doesn't. */
function useTheme(root: ShadowRoot | undefined, theme: ThemeChoice | undefined, fitter: Fitter) {
  const sheet = useMemo(() => theme && sheetOf(theme), [theme]);
  const use = typeof theme === "object" ? theme.use : theme;
  useLayoutEffect(() => {
    if (root && sheet) root.adoptedStyleSheets = [engineSheet(), sheet];
  }, [root, sheet]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked for each other theme.
  useLayoutEffect(() => {
    for (const body of root?.querySelectorAll<HTMLElement>(".body") ?? []) fitter.ask(body);
  }, [root, use, fitter]);
}

/**
 * `drawn` is another object only when something of it is another. `page` is the id of the page to show: the first one until somebody says
 * which.
 */
export function Stage({ source, drawn, page }: { source: Source; drawn: Drawn; page?: string }) {
  const { host, root, size } = useRoot();
  const readers = useReaders(source);
  const fitter = useMemo(() => new Fitter((runs) => host.current?.setAttribute("data-fits", String(runs))), [host]);
  const shared = useMemo<Shared | undefined>(
    () => readers && { source, history: together((...asked) => source.history(...asked)), readers, fitter },
    [source, readers, fitter],
  );

  const { own } = drawn;
  const { screen } = own;
  const shown = screen?.pages.find((one) => one.id === page) ?? screen?.pages[0];
  useTheme(root, shown?.theme ?? screen?.theme, fitter);
  const items = useMemo(() => (screen && shown && size ? place(screen, shown, size) : []), [screen, shown, size]);
  const { cards, boxes, widgets, units, known } = useParts(drawn, items);

  const draw = ({ card: { id, widget: name }, floats }: Item) => {
    const [card, box] = [cards.get(id), boxes.get(id)];
    // A pinned rail has its room already, and is drawn later.
    if (!name || !card || !box || !shared) return null;
    const given = { card, box, floats, units, known, shared, widget: widgets.get(name), gone: whyGone(name, own) };
    return <Card key={id} {...given} />;
  };
  return (
    <div ref={host} className="host">
      {root &&
        shared &&
        createPortal(
          <div className="stage" data-page={shown?.id}>
            {items.map(draw)}
          </div>,
          root,
        )}
    </div>
  );
}
