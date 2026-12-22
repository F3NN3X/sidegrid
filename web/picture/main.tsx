// Draws a widget in several sizes, or a page of a screen, with made-up values and a clock that stands still. It asks nobody for a value.
//   ?widget=sidegrid/cpu&sizes=200x120,480x260&theme=sidegrid/classic&samples=usual,long
//   ?screen=sidegrid/starter&page=game
// &settings={"columns":1} are those of the widget, and &values={"cpu.load":7} are read in the place of the made-up ones.
//   ?desk=1 is one page with as much on it as a page has
// The themes are those that come with Sidegrid, and the ones the checker is tried on.
// What there is to say of the pictures is in window.pictures, when all of them are drawn.
import { createRoot } from "react-dom/client";
import everything from "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/all/widget.json";
import { namesIn } from "../engine/logic/condition";
import type { Drawn, Source } from "../engine/source";
import { Stage } from "../engine/stage";
import type { Outfit } from "../engine/theme/wardrobe";
import type { Screen, Source as SourceFile, ThemeChoice, Widget, WireOwnScreen } from "../formats/types";
import { look, type Problem } from "./look";
import "./picture.css";
import { historyOf, knownOf, NOW, pictureOf, SAMPLES, type Sample, valuesOf } from "./samples";
import { themeFile, themeOf, themes } from "./themes";

type Files<T> = Record<string, T>;
const files = <T,>(found: Files<unknown>): Files<T> =>
  Object.fromEntries(Object.entries(found).map(([path, file]) => [`sidegrid/${path.split("/").at(-2)}`, file as T]));
const widgets = files<Widget>(
  import.meta.glob("../../builtin/widgets/*/widget.json", { eager: true, import: "default" }),
);
/**
 * The test package's widget that names every element: it is held to being drawn. Without its `needs`, which use every form of a condition
 * and so never hold all at once.
 */
widgets["f3nn3x.everything/all"] = { ...everything, needs: undefined } as unknown as Widget;
const screens = files<Screen>(
  import.meta.glob("../../builtin/screens/*/screen.json", { eager: true, import: "default" }),
);
const sources = Object.values(
  files<SourceFile>(import.meta.glob("../../builtin/sources/*/source.json", { eager: true, import: "default" })),
);
const known = knownOf(sources);

/** The values the query gives. */
const own = Object.entries<unknown>(JSON.parse(new URLSearchParams(location.search).get("values") ?? "{}"));

/** What is drawn when nobody says how large. */
const USUAL = { width: 420, height: 240 };
const LARGE = 1.8;

interface Picture {
  name: string;
  size: { width: number; height: number };
  sample: Sample;
  screen: Screen;
  page?: string;
}
export interface Said extends Problem {
  name: string;
  size: string;
  sample: Sample;
}
declare global {
  interface Window {
    pictures: Promise<Said[]>;
  }
}

function sourceOf(sample: Sample, needs: string[]): Source {
  const values = new Map([...valuesOf(sources, sample, needs), ...own]);
  return {
    values: { listen: () => () => {}, get: (name) => values.get(name), age: () => 0 },
    clock: { now: () => NOW, every: () => () => {} },
    history: async (name, minutes) => historyOf(name, minutes, values.get(name)),
    wonder: () => {},
    file: pictureOf,
    theme: themeOf,
    themeFile,
    run: async () => false,
    touch: async () => false,
    seen: async () => false,
  };
}

function drawnOf(screen: Screen): Drawn {
  const own: WireOwnScreen = {
    version: "1",
    // A picture stands still.
    display: { effects: "none" },
    screen,
    widgets,
    themes: Object.fromEntries(themes.map((name) => [name, "1"])),
    changes: {},
    gone: [],
    lacks: {},
    values: known.map(({ id }) => id),
    units: { temperature: "C", wind: "m/s", clock: "24", seconds: true, date: "en-GB" },
  };
  return { own, known, units: own.units };
}

const onDesk = (id: string, at: number[], settings?: Record<string, unknown>, widget = id) => ({
  id,
  widget: `sidegrid/${widget}`,
  at,
  settings,
});
/** A page with as much on it as a page has. */
const DESK = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [
        onDesk("glance", [0, 0, 12, 1]),
        onDesk("system", [0, 1, 6, 3]),
        onDesk("cores", [6, 1, 3, 3]),
        onDesk("history", [9, 1, 3, 3]),
        onDesk("cpu", [0, 4, 3, 2]),
        onDesk("drives", [3, 4, 3, 2]),
        onDesk("traffic", [6, 4, 3, 2]),
        onDesk("clock", [9, 4, 2, 2], { value: "now" }, "value"),
        onDesk("memory", [11, 4, 1, 2], { value: "mem.load" }, "value"),
      ],
    },
  ],
} as unknown as Screen;

/** A screen with nothing on it but this widget. */
const alone = (widget: string, size: Picture["size"], theme: ThemeChoice, settings: Record<string, unknown>) =>
  ({
    format: 1,
    title: "Picture",
    size,
    grid: { columns: 1, rows: 1, gap: 0, pad: 0 },
    theme,
    pages: [{ id: "one", title: "One", cards: [{ id: "card", widget, at: [0, 0, 1, 1], settings }] }],
  }) as Screen;

function sizesOf(widget: string, asked: string | null): Picture["size"][] {
  if (asked)
    return asked.split(",").map((size) => ({ width: Number.parseInt(size, 10), height: Number(size.split("x")[1]) }));
  const { min, usual = USUAL } = widgets[widget]?.size ?? {};
  return [...(min ? [min] : []), usual, { width: usual.width * LARGE, height: usual.height * LARGE }];
}

/** A row of pictures for each size, one for each kind of values. */
function pictures(query: URLSearchParams): Picture[][] {
  const palette = query.get("palette");
  const use = query.get("theme") ?? "sidegrid/classic";
  const theme = palette ? { use, palette } : use;
  const samples = SAMPLES.filter((sample) => (query.get("samples") ?? sample).includes(sample));
  const of = query.get("desk") ? "desk" : query.get("screen");
  if (of) {
    const screen = of === "desk" ? DESK : screens[of];
    const page = query.get("page") ?? undefined;
    return samples.map((sample) => [{ name: of, size: screen.size, sample, screen: { ...screen, theme }, page }]);
  }
  const name = query.get("widget") ?? "sidegrid/value";
  const settings = JSON.parse(query.get("settings") ?? "{}");
  return sizesOf(name, query.get("sizes")).map((size) =>
    samples.map((sample) => ({ name, size, sample, screen: alone(name, size, theme, settings) })),
  );
}

const sizeOf = ({ size }: Picture) => `${size.width}x${size.height}`;
/** What each picture wears now. */
const outfits: (Outfit | undefined)[] = [];
function wornBy() {
  const at = outfits.push(undefined) - 1;
  return (outfit: Outfit) => {
    outfits[at] = outfit;
  };
}
const made = pictures(new URLSearchParams(location.search)).map((row) =>
  row.map((picture) => {
    const needs = Object.values(widgets).flatMap(({ needs }) => (needs === undefined ? [] : namesIn(needs)));
    return { ...picture, source: sourceOf(picture.sample, needs), drawn: drawnOf(picture.screen), worn: wornBy() };
  }),
);

/** What of the theme isn't as it says: in words, and as the parts that are drawn in a plain way until they have their own. */
const ofTheme = ({ said, whole }: Outfit): Pick<Problem, "what" | "of">[] => [
  ...said.map((of) => ({ what: "theme" as const, of })),
  ...whole.odd.map(({ of, what }) => ({ what: "plain" as const, of: `${of} ${what}` })),
];

/** What a widget or a screen has that isn't drawn yet. */
function laterIn({ screen }: Picture): Pick<Problem, "what" | "of">[] {
  const used = screen.pages.flatMap(({ cards }) => cards.map(({ widget }) => widgets[widget]));
  const found = [];
  // A picture behind a card or an element is drawn. A video isn't yet.
  const views = used.map((widget) => [widget?.view, widget?.layouts, widget?.backdrop]);
  if (/"backdrop":\{[^{}]*"video":/.test(JSON.stringify(views))) found.push("backdrop");
  const pictures = [screen, ...screen.pages].map(({ background }) => background?.picture);
  if (pictures.some((name) => /^https?:/.test(name ?? ""))) found.push("picture from the internet");
  return found.map((of) => ({ what: "later", of }));
}

createRoot(document.getElementById("app") as HTMLElement).render(
  made.map((row) => (
    <section key={sizeOf(row[0])}>
      {row.map((one) => (
        <figure key={one.sample}>
          <figcaption>
            {one.name} {sizeOf(one)} {one.sample}
          </figcaption>
          <div className="picture" style={one.size}>
            <Stage source={one.source} drawn={one.drawn} page={one.page} worn={one.worn} />
          </div>
        </figure>
      ))}
    </section>
  )),
);

const frame = () => new Promise((done) => requestAnimationFrame(done));
const cardsIn = (host: Element) => [...(host.shadowRoot?.querySelectorAll(".card") ?? [])];

const WAITING = ".body .picture:not([data-there]), .backdrop[data-wanted]:not([data-there])";
const hostOf = (card: Element) => (card.getRootNode() as ShadowRoot).host;

/** When every card has its size, and what was asked for has come. */
async function ready(): Promise<Element[]> {
  const all = made.flat().length;
  for (;;) {
    await frame();
    const hosts = [...document.querySelectorAll(".host")];
    const cards = hosts.flatMap(cardsIn);
    const isDone = (card: Element) => card.querySelector(".body[data-fitted], .trouble") !== null;
    // With a font that comes late, everything gets another size.
    if (!outfits.every((outfit) => outfit?.isWhole)) continue;
    // A picture has a size of its own, so it is there first. Nobody knows one where values are missing.
    if (
      cards.some(
        (card) => made.flat()[hosts.indexOf(hostOf(card))]?.sample !== "missing" && card.querySelector(WAITING),
      )
    )
      continue;
    if (hosts.length === all && hosts.every((host) => cardsIn(host).length > 0) && cards.every(isDone)) break;
  }
  await frame();
  await frame();
  return [...document.querySelectorAll(".host")];
}

window.pictures = ready().then((hosts) => [
  ...outfits
    .slice(-1)
    .flatMap((outfit) => (outfit ? ofTheme(outfit) : []))
    .map((said) => ({ name: "theme", size: "", sample: SAMPLES[0], ...said })),
  ...laterIn(made.flat()[0]).map((said) => ({ name: made.flat()[0].name, size: "", sample: SAMPLES[0], ...said })),
  ...hosts.flatMap((host, i) => {
    const { name, sample, ...one } = made.flat()[i];
    return cardsIn(host).flatMap((card) =>
      look(card).map((said) => ({ name, size: sizeOf({ name, sample, ...one }), sample, ...said })),
    );
  }),
]);
