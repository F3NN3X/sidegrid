// Draws a widget in several sizes, or a page of a screen, with made-up values and a clock that stands still. It asks nobody for a value.
//   ?widget=sidegrid/cpu&sizes=200x120,480x260&theme=sidegrid/classic&samples=usual,long
//   ?screen=sidegrid/starter&page=game
// &settings={"columns":1} are those of the widget, and &values={"cpu.load":7} are read in the place of the made-up ones.
//   ?desk=1 is one page with as much on it as a page has
// The themes are those that come with Sidegrid, and the ones the checker is tried on.
// What there is to say of the pictures is in window.pictures, when all of them are drawn.
// The command `sidegrid picture` gives it what to draw instead (given.ts).
import { createRoot } from "react-dom/client";
import everything from "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/all/widget.json";
import drawn from "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/drawn/widget.json";
import map from "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/memory-map/widget.json";
import { arrange } from "../engine/arrange";
import { namesIn } from "../engine/logic/condition";
import type { Drawn, Source } from "../engine/source";
import { Stage } from "../engine/stage";
import type { Outfit } from "../engine/theme/wardrobe";
import { Known } from "../engine/values/known";
import { Names } from "../engine/values/names";
import type { Screen, Source as SourceFile, ThemeChoice, Widget, WireOwnScreen } from "../formats/types";
import { boardOf, boardWidgets } from "./board";
import { at, type Frame, fileOf, given, heard, tell } from "./given";
import { look, type Problem } from "./look";
import "./picture.css";
import { CHOSEN, historyOf, knownOf, NOW, nowOf, pictureOf, playedOf, SAMPLES, type Sample, valuesOf } from "./samples";
import { slowIn } from "./slow";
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
if (!given)
  Object.assign(widgets, {
    "f3nn3x.everything/all": { ...everything, needs: undefined },
    "f3nn3x.everything/drawn": drawn,
    "f3nn3x.everything/memory-map": map,
  });
Object.assign(widgets, given && boardWidgets, given?.widgets);
/** Of the test package's widgets, or of those the command draws. */
const scripts: Record<string, string> = { ...given?.scripts };
for (const [path, source] of Object.entries(
  import.meta.glob<string>(
    "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/widgets/*/view.js",
    {
      eager: true,
      query: "?raw",
      import: "default",
    },
  ),
))
  scripts[`f3nn3x.everything/${path.split("/").at(-2)}`] = source;
const screens = files<Screen>(
  import.meta.glob("../../builtin/screens/*/screen.json", { eager: true, import: "default" }),
);
const sources = [
  ...Object.values(
    files<SourceFile>(import.meta.glob("../../builtin/sources/*/source.json", { eager: true, import: "default" })),
  ),
  ...(given?.sources ?? []),
];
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
  title?: string;
  effects?: boolean;
}
export interface Said extends Problem {
  name: string;
  size: string;
  sample: Sample;
  /** The number of the picture it is on, and the card. */
  picture?: number;
  card?: string;
}
declare global {
  interface Window {
    pictures: Promise<Said[]>;
    /** The layouts that are on them. */
    layouts: string[];
  }
}

function sourceOf(sample: Sample, needs: string[]): Source {
  const values = new Map([...valuesOf(sources, sample, needs), ...own]);
  return {
    values: { listen: () => () => {}, get: (name) => values.get(name), age: () => 0 },
    clock: { now: () => NOW, every: () => () => {} },
    history: async (name, minutes) => historyOf(name, minutes, nowOf(name, values, known)),
    wonder: () => {},
    file: async (name) => (/^(files|mine)\//.test(name) ? fileOf(name) : pictureOf(name)),
    stream: playedOf,
    // Nothing is loaded for a picture: the frame is empty, with the address in it.
    frame: () => undefined,
    theme: themeOf,
    themeFile,
    run: async () => ({ isDone: false }),
    touch: async () => ({ isDone: false }),
    answer: async () => ({ isDone: false }),
    connection: () => undefined,
    onLost: () => () => {},
    seen: async () => false,
  };
}

/** The widgets and themes it names that aren't here, and their packages. */
function lacking({ theme, pages }: Screen): Pick<WireOwnScreen, "gone" | "lacks"> {
  const choices = [theme, ...pages.map((page) => page.theme)];
  const worn = choices.flatMap((choice) => (typeof choice === "object" ? choice.use : (choice ?? [])));
  const used = pages.flatMap(({ cards }) => cards.flatMap(({ widget }) => widget ?? []));
  const gone = [...worn.filter((name) => !themes.includes(name)), ...used.filter((name) => !widgets[name])];
  return { gone, lacks: Object.fromEntries(gone.map((name) => [name.split("/")[0], "missing"])) };
}

function drawnOf({ screen, effects }: Picture): Drawn {
  const own: WireOwnScreen = {
    version: "1",
    // A picture stands still, unless it is one of the effects.
    display: { effects: effects ? "full" : "none" },
    screen,
    widgets,
    scripts,
    themes: Object.fromEntries(themes.map((name) => [name, "1"])),
    changes: {},
    ...lacking(screen),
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

/** What a widget shows only once its user has given something: a date, or a picture and a web page, neither of which anybody fetches here. */
function examplesOf(widget: Widget | undefined): Record<string, string> {
  const pages = [...JSON.stringify(widget ?? {}).matchAll(/"web":"\{set\.([\w-]+)\}"/g)].map(([, id]) => id);
  const typed = (widget?.settings ?? []).flatMap((one) => {
    if (one.type === "time" && one.default === "") return [[one.id, CHOSEN]];
    if (one.type === "picture") return [[one.id, "https://example.com/picture.jpg"]];
    return one.type === "text" && !one.default && pages.includes(one.id) ? [[one.id, "https://example.com/"]] : [];
  });
  return Object.fromEntries(typed);
}

/** A screen with nothing on it but this widget. */
const alone = (
  widget: string,
  size: Picture["size"],
  theme: ThemeChoice,
  sample: Sample,
  own: Record<string, unknown>,
) => {
  const settings = { ...(sample === "missing" ? undefined : examplesOf(widgets[widget])), ...own };
  return {
    format: 1,
    title: "Picture",
    size,
    grid: { columns: 1, rows: 1, gap: 0, pad: 0 },
    theme,
    pages: [{ id: "one", title: "One", cards: [{ id: "card", widget, at: [0, 0, 1, 1], settings }] }],
  } as Screen;
};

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
    samples.map((sample) => ({ name, size, sample, screen: alone(name, size, theme, sample, settings) })),
  );
}

/** One that the command asks for. */
function pictureFrom({ title, width, height, sample, effects, theme = "sidegrid/classic", ...of }: Frame): Picture {
  const size = { width, height };
  const own = of.widget
    ? alone(of.widget, size, theme, sample, of.settings ?? {})
    : (of.screen ?? boardOf(size, theme));
  return { name: of.widget ?? title, title, size, sample, effects, screen: own, page: of.page };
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
const asked = given?.rows.map((row) => row.map(pictureFrom)) ?? pictures(new URLSearchParams(location.search));
const made = asked.map((row) =>
  row.map((picture) => {
    const needs = Object.values(widgets).flatMap(({ needs }) => (needs === undefined ? [] : namesIn(needs)));
    return { ...picture, source: sourceOf(picture.sample, needs), drawn: drawnOf(picture), worn: wornBy() };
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
  return found.map((of) => ({ what: "later", of }));
}

/** Which layout its widget has on a picture with nothing else on it. */
function layoutOf({ name, size, screen, source }: (typeof made)[number][number]): string | undefined {
  const [widget, card] = [widgets[name], screen.pages[0]?.cards[0]];
  if (!widget || !card) return undefined;
  const infos = new Known(
    new Map(known.map((value) => [value.id, value])),
    known.map(({ id }) => id),
  );
  const names = Names.of(card, widget, infos, new Map(Object.entries(widget.my ?? {})));
  const look = { live: source.values.get, own: () => {}, isOld: () => false, now: () => NOW, state: () => undefined };
  return arrange(widget, card, size, names, look)?.name;
}
const layouts = made.flat().map(layoutOf);
window.layouts = [...new Set(layouts.filter((one) => one !== undefined))];

const whole = made.map((row, i) => (
  // biome-ignore lint/suspicious/noArrayIndexKey: they never change.
  <section key={i}>
    {row.map((one, at) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: they never change.
      <figure key={at}>
        <figcaption>{one.title ?? `${one.name} ${sizeOf(one)} ${one.sample}`}</figcaption>
        <div className="picture" style={one.size}>
          <Stage source={one.source} drawn={one.drawn} page={one.page} worn={one.worn} />
        </div>
      </figure>
    ))}
  </section>
));
const show = () => createRoot(document.getElementById("app") as HTMLElement).render(whole);

const frame = () => new Promise((done) => requestAnimationFrame(done));
const cardsIn = (host: Element) => [...(host.shadowRoot?.querySelectorAll(".card") ?? [])];

const WAITING =
  ".body .picture:not([data-there]), .backdrop[data-wanted]:not([data-there]), .video[data-wanted]:not([data-there])";
/** A script's drawing comes once its box has a size. One that has no room, or whose script is wrong, never does. */
const isDrawing = (card: Element) =>
  !card.querySelector(".trouble") &&
  [...card.querySelectorAll(".draw:not([data-there])")].some((node) => node.clientWidth > 0 && node.clientHeight > 0);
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
    if (
      hosts.length === all &&
      hosts.every((host) => cardsIn(host).length > 0) &&
      cards.every(isDone) &&
      !cards.some(isDrawing)
    )
      break;
  }
  // What fades in, such as why a card shows nothing yet, is there on the picture. Loops go on.
  for (const host of document.querySelectorAll(".host"))
    for (const one of host.shadowRoot?.getAnimations() ?? [])
      if (Number.isFinite(one.effect?.getComputedTiming().endTime)) one.finish();
  await frame();
  await frame();
  return [...document.querySelectorAll(".host")];
}

/** What the engine says on a card itself. */
function emptyIn(card: Element): Pick<Problem, "what" | "of">[] {
  const trouble = [...card.querySelectorAll(".trouble")].map(({ textContent }) => textContent ?? "");
  return [...new Set(trouble)].map((of) => ({ what: "not drawn", of }));
}

function saidOf(hosts: Element[]): Said[] {
  return hosts.flatMap((host, i) => {
    const { name, sample, ...one } = made.flat()[i];
    return cardsIn(host).flatMap((card) => {
      const where = given && { picture: i, card: card.getAttribute("data-card") ?? undefined };
      const found = [...look(card), ...(given ? emptyIn(card) : [])];
      return found.map((said) => ({ name, size: sizeOf({ name, sample, ...one }), sample, ...where, ...said }));
    });
  });
}

const first = made.flat()[0];
const inAll = (all: Pick<Problem, "what" | "of">[], name: string): Said[] =>
  all.map((said) => ({ name, size: "", sample: SAMPLES[0], ...said }));

/** For the tests: this is one theme, and one widget or one screen. */
async function drawAsked(): Promise<Said[]> {
  show();
  const hosts = await ready();
  return [
    ...inAll(
      outfits.slice(-1).flatMap((outfit) => (outfit ? ofTheme(outfit) : [])),
      "theme",
    ),
    ...inAll(laterIn(first), first.name),
    ...saidOf(hosts),
  ];
}

/** For the command. */
async function drawGiven(about: string | undefined): Promise<Said[]> {
  const slow = about ? await slowIn(await themeOf({ use: about })) : [];
  at("the picture");
  show();
  const hosts = await ready();
  const said = saidOf(hosts).filter(({ what }) => !(about && what === "not drawn"));
  if (made.flat().some(({ effects }) => effects)) {
    at("the effects");
    await watched(hosts);
  }
  const effects = [...new Set(heard)].flatMap((line) => {
    const [, of] = /^[^ ]+: ((?:The effect "|The effects can't).*)$/.exec(line) ?? [];
    return of ? [{ what: "effect" as const, of }] : [];
  });
  // Its effects are drawn, though the engine counts them among what isn't yet.
  // A widget is drawn in themes that were looked at by themselves. A screen can name one that isn't here.
  const worn = about || first.page ? outfits.slice(0, 1) : [];
  const themed = worn.flatMap((one) => (one ? ofTheme(one) : [])).filter(({ of }) => !of.startsWith("effects "));
  const drawnIn = window.layouts.map((of) => ({ what: "layout" as const, of }));
  return [
    ...inAll([...slow, ...effects, ...themed, ...drawnIn], "theme"),
    ...inAll(laterIn(first), first.name),
    ...said,
  ];
}

/** Milliseconds the effects are looked at, from when they last began. One that hangs is given more and more time, and stopped after 2.6 s. */
const WATCHED = 4000;
/** Until they are there at all. */
const PATIENCE = 12_000;

/** Lets the effects run. When one is stopped for being silent the others begin again, on other canvases. */
async function watched(hosts: Element[]) {
  const canvases = () => hosts.flatMap((host) => [...(host.shadowRoot?.querySelectorAll("canvas[data-layer]") ?? [])]);
  const isOff = () => outfits.every((outfit) => (outfit?.whole.effects?.made.own ?? []).length === 0);
  let [known, since]: [Element[], number] = [[], performance.now()];
  for (;;) {
    await frame();
    const [now, at] = [canvases(), performance.now()];
    if (now.length !== known.length || now.some((one, i) => one !== known[i])) [known, since] = [now, at];
    const isOver = known.length === 0 && heard.some((line) => line.includes("The effect"));
    if (isOff() || isOver || at - since > (known.length > 0 ? WATCHED : PATIENCE)) return;
  }
}

window.pictures = given ? drawGiven(given.about) : drawAsked();
if (given) tell(window.pictures);
