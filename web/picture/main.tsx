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
import { UNKNOWN } from "../engine/values/format";
import { Known } from "../engine/values/known";
import { asItComes, Names, within } from "../engine/values/names";
import type { Screen, Source as SourceFile, ThemeChoice, Widget, WireOwnScreen } from "../formats/types";
import { boardOf, boardWidgets } from "./board";
import { at, type Frame, fileOf, given, goesOn, heard, tell } from "./given";
import { look, lookAtRail, type Problem } from "./look";
import "./picture.css";
import {
  CHOSEN,
  CHOSEN_ROWS,
  historyOf,
  knownOf,
  NOW,
  nowOf,
  pictureOf,
  playedOf,
  SAMPLES,
  type Sample,
  symbols,
  valuesOf,
} from "./samples";
import { slowIn } from "./slow";
import { sweep } from "./sweep";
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
  ...(given?.own ?? []).map((text): SourceFile => JSON.parse(text)),
  ...(given?.sources ?? []),
];
/** What the command read just now goes before what was there when this page was built. */
const known = [...new Map(knownOf(sources).map((value) => [value.id, value])).values()];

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
  /** With the details of the first item of its list open. */
  open?: boolean;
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

for (const [, name] of JSON.stringify(widgets).matchAll(/"symbol":"\{(?:[^{}"]*\.)?([\w-]+)\}"/g)) symbols.add(name);

/** Those without which a widget only says that there is nothing to show. */
const needs = Object.values(widgets).flatMap((widget) =>
  widget.needs === undefined ? [] : namesIn(widget.needs).map((name) => asItComes(name, widget)),
);
/** What stands for the connections of a card that shows all of them, as the command makes their values up (picture/jobs.rs). */
const MADE_UP = [
  ["sidegrid-1", "Shelf"],
  ["sidegrid-2", "Hallway"],
  ["sidegrid-3", "Window"],
];
const valued = new Map<Sample, Map<string, unknown>>();
/** The values of a kind: the same ones for all pictures. */
function valuesFor(sample: Sample) {
  const examples = sample === "usual" ? Object.entries(given?.examples ?? {}) : [];
  const values = valued.get(sample) ?? new Map([...valuesOf(sources, sample, needs), ...examples, ...own]);
  // The saved answers are the same for each connection: only their names tell them apart.
  if (sample === "usual")
    for (const [id, name] of MADE_UP)
      for (const of of values.keys()) if (of.startsWith("pkg.") && of.endsWith(`.${id}.name`)) values.set(of, name);
  valued.set(sample, values);
  return values;
}

function sourceOf(sample: Sample): Source {
  const values = valuesFor(sample);
  return {
    values: { listen: () => () => {}, get: (name) => values.get(name), age: () => 0 },
    clock: { now: () => NOW, every: () => () => {} },
    history: async (name, minutes, above) => historyOf(name, minutes, nowOf(name, values, known), above),
    wonder: () => {},
    file: async (name) => (/^(files|mine)\//.test(name) ? fileOf(name) : pictureOf(name)),
    stream: playedOf,
    // A picture of a page doesn't wait for a video: the colour under it is seen.
    video: async () => undefined,
    // Nothing is loaded for a picture: the frame is empty, with the address in it.
    frame: () => undefined,
    theme: themeOf,
    themeFile,
    // One of the user's own isn't in a picture that is made for others.
    font: async () => [],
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

const infos = new Known(
  new Map(known.map((value) => [value.id, value])),
  known.map(({ id }) => id),
);
const namesOf = (widget: Widget, card: Screen["pages"][number]["cards"][number]) =>
  Names.of(card, widget, infos, new Map(Object.entries(widget.my ?? {})));
const lookAt = (values: Map<string, unknown>) => ({
  live: (name: string) => values.get(name),
  own: () => {},
  isOld: () => false,
  now: () => NOW,
  state: () => undefined,
});

/** The widget with the first item of its list open. As it is when there is none. */
function opened({ name, screen, sample }: Picture): Record<string, Widget> {
  const [widget, card] = [widgets[name], screen.pages[0].cards[0]];
  if (!widget?.details) return widgets;
  const { open, from } = widget.details;
  const names = namesOf(widget, card);
  const look = lookAt(valuesFor(sample));
  const list = names.get(names.whole(from)(look), look);
  const key = Array.isArray(list) ? within(list[0], [names.info(from).key ?? "id"], "id") : undefined;
  if (typeof key !== "string" && typeof key !== "number") return widgets;
  return { ...widgets, [name]: { ...widget, my: { ...widget.my, [open.replace(/^my\./, "")]: key } } };
}

function drawnOf(picture: Picture): Drawn {
  const { screen, effects, open } = picture;
  const own: WireOwnScreen = {
    version: "1",
    // A picture stands still, unless it is one of the effects.
    display: { effects: effects ? "full" : "none" },
    screen,
    widgets: open ? opened(picture) : widgets,
    scripts,
    themes: Object.fromEntries(themes.map((name) => [name, "1"])),
    changes: {},
    ...lacking(screen),
    values: known.map(({ id }) => id),
    units: { temperature: "C", wind: "m/s", clock: "24", showSeconds: true, date: "en-GB" },
    connections: screen.pages
      .flatMap(({ cards }) => cards)
      .filter((card) => card.connections === "all" && card.widget)
      .flatMap(({ widget = "" }) => widgets[widget]?.source ?? `pkg.${widget.split("/")[0]}`)
      .filter((of, at, all) => all.indexOf(of) === at)
      .flatMap((of) => MADE_UP.map(([id, name]) => ({ id, name, of }))),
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

/** What a widget shows only once its user has given something: a date, some rows of a list, or a picture and a web page, neither of which anybody fetches here. */
function examplesOf(widget: Widget | undefined): Record<string, unknown> {
  const all = JSON.stringify(widget ?? {});
  const pages = [...all.matchAll(/"web":"\{set\.([\w-]+)\}"/g)].map(([, id]) => id);
  const chosen = new Set([...all.matchAll(/"repeat":"set\.([\w-]+)"/g)].map(([, id]) => id));
  const typed = (widget?.settings ?? []).flatMap((one): [string, unknown][] => {
    if (one.type === "time" && one.default === "") return [[one.id, CHOSEN]];
    if (one.type === "choice" && one.many && chosen.has(one.id)) return [[one.id, CHOSEN_ROWS]];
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
function pictureFrom({
  title,
  width,
  height,
  sample,
  effects,
  open,
  theme = "sidegrid/classic",
  ...of
}: Frame): Picture {
  const size = { width, height };
  const own = of.widget
    ? alone(of.widget, size, theme, sample, of.settings ?? {})
    : (of.screen ?? boardOf(size, theme));
  return { name: of.widget ?? title, title, size, sample, effects, open, screen: own, page: of.page };
}

const sizeOf = ({ size }: Pick<Picture, "size">) => `${size.width}x${size.height}`;
/** A picture with all it takes to draw it, and what it wears now. */
function madeOf(picture: Picture) {
  const now: { outfit?: Outfit } = {};
  const worn = (outfit: Outfit) => {
    now.outfit = outfit;
  };
  return { ...picture, source: sourceOf(picture.sample), drawn: drawnOf(picture), worn, now };
}
export type Made = ReturnType<typeof madeOf>;
const asked = given?.rows.map((row) => row.map(pictureFrom)) ?? pictures(new URLSearchParams(location.search));
const made = asked.map((row) => row.map(madeOf));
const outfitsNow = () => made.flat().map(({ now }) => now.outfit);

/** What of the theme isn't as it says: in words, and as the parts that are drawn in a plain way until they have their own. */
const ofTheme = ({ said, whole }: Outfit): Pick<Problem, "what" | "of">[] => [
  ...said.map((of) => ({ what: "theme" as const, of })),
  ...whole.odd.map(({ of, what }) => ({ what: "plain" as const, of: `${of} ${what}` })),
];

/** Which layout its widget has on a picture with nothing else on it. */
function layoutOf({ name, size, screen, sample }: Picture): string | undefined {
  const [widget, card] = [widgets[name], screen.pages[0]?.cards[0]];
  if (!widget || !card) return undefined;
  return arrange(widget, card, size, namesOf(widget, card), lookAt(valuesFor(sample)))?.name;
}
const layouts = made.flat().map(layoutOf);
window.layouts = [...new Set(layouts.filter((one) => one !== undefined))];

const Picture = ({ one: { title, name, size, sample, source, drawn, page, worn } }: { one: Made }) => (
  <figure>
    <figcaption>{title ?? `${name} ${sizeOf({ size })} ${sample}`}</figcaption>
    <div className="picture" style={size}>
      <Stage source={source} drawn={drawn} page={page} worn={worn} />
    </div>
  </figure>
);
const whole = made.map((row, i) => (
  // biome-ignore lint/suspicious/noArrayIndexKey: they never change.
  <section key={i}>
    {row.map((one, at) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: they never change.
      <Picture key={at} one={one} />
    ))}
  </section>
));
const show = () => createRoot(document.getElementById("app") as HTMLElement).render(whole);

const frame = () => new Promise((done) => requestAnimationFrame(done));
/** The cards, and what a card opened over the page. */
const cardsIn = (host: Element) => [...(host.shadowRoot?.querySelectorAll(".card, .panels > .panel") ?? [])];

/** One that has no name isn't waited for: a row without a cover has its letters. */
const WAITING = ":is(.body .picture, .initials img, .backdrop, .video)[data-wanted]:not([data-there])";
/** A script's drawing comes once its box has a size. One that has no room, or whose script is wrong, never does. */
const isDrawing = (card: Element) =>
  !card.querySelector(".trouble") &&
  [...card.querySelectorAll(".draw:not([data-there])")].some((node) => node.clientWidth > 0 && node.clientHeight > 0);
const hostOf = (card: Element) => (card.getRootNode() as ShadowRoot).host;

/** Whether it has its size, and what it opened too. */
const isDone = (card: Element) =>
  card.querySelector(".body[data-fitted], .trouble") !== null &&
  [...card.querySelectorAll(".details > .body")].every((body) => body.matches("[data-fitted]"));

/** What is done until all of it is there. */
const PICTURE = "the picture";
/** Milliseconds a picture or a drawing is waited for once all else is there. One that comes at all is there much sooner. */
const COMES = 5000;
/** Frames until a video knows whether it is seen. */
const SEEN = 3;
/** What of a card never came. */
type Late = Map<Element, Pick<Problem, "what" | "of">[]>;

function lateOn(card: Element): Pick<Problem, "what" | "of">[] {
  const names = new Set([...card.querySelectorAll(WAITING)].map((node) => node.getAttribute("data-wanted") ?? ""));
  return [...names, ...(isDrawing(card) ? ["the drawing of its script"] : [])].map((of) => ({ what: "not there", of }));
}

/** When every card has its size, and what was asked for has come or never will; and what didn't. */
export async function ready(all: Made[]): Promise<[hosts: Element[], late: Late]> {
  let since: number | undefined;
  // A video is only wanted once it is known that somebody can see it, which is a frame or two later.
  let quiet = 0;
  let waiting: Element[] = [];
  const hosts = () => [...document.querySelectorAll(".host")];
  const madeFor = (card: Element) => all[hosts().indexOf(hostOf(card))];
  // A picture has a size of its own, so it is there first. Nobody knows one where values are missing.
  const goes = goesOn(PICTURE);
  const isWaiting = (card: Element) =>
    (madeFor(card)?.sample !== "missing" && card.querySelector(WAITING) !== null) || isDrawing(card);
  for (;;) {
    await frame();
    goes();
    // With a font that comes late, everything gets another size.
    if (!all.every(({ now }) => now.outfit?.isWhole)) continue;
    const now = hosts();
    const cards = now.flatMap(cardsIn);
    if (now.length !== all.length || !now.every((host) => cardsIn(host).length > 0) || !cards.every(isDone)) continue;
    waiting = cards.filter(isWaiting);
    quiet = waiting.length === 0 ? quiet + 1 : 0;
    if (quiet > SEEN) break;
    if (quiet > 0) continue;
    since ??= performance.now();
    if (performance.now() - since > COMES) break;
  }
  await still();
  return [hosts(), new Map(waiting.map((card) => [card, lateOn(card)]))];
}

/** Frames without anything that moves, after which nothing will. */
const QUIET = 2;
/** Has all that fades in there at once, such as why a card shows nothing yet, until nothing more begins. Loops go on. */
async function still() {
  for (let quiet = 0; quiet < QUIET; ) {
    const moving = [...document.querySelectorAll(".host")].flatMap((host) =>
      (host.shadowRoot?.getAnimations() ?? []).filter(
        (one) => one.playState !== "finished" && Number.isFinite(one.effect?.getComputedTiming().endTime),
      ),
    );
    for (const one of moving) one.finish();
    quiet = moving.length > 0 ? 0 : quiet + 1;
    await frame();
  }
}

/** What the engine says on a card itself, and the icons that nothing is drawn for. */
function emptyIn(card: Element): Pick<Problem, "what" | "of">[] {
  const trouble = [...card.querySelectorAll(".trouble")].map(({ textContent }) => textContent ?? "");
  const icons = [...card.querySelectorAll('[data-icon]:not([data-icon=""]):empty')];
  const named = icons.map((node) => node.getAttribute("data-icon") ?? "").filter((name) => name !== UNKNOWN);
  return [
    ...[...new Set(trouble)].map((of) => ({ what: "not drawn" as const, of })),
    ...[...new Set(named)].map((of) => ({ what: "no icon" as const, of })),
  ];
}

function saidOf(hosts: Element[], late: Late): Said[] {
  return hosts.flatMap((host, i) => {
    const { name, sample, ...one } = made.flat()[i];
    const rails = [...(host.shadowRoot?.querySelectorAll(".rail") ?? [])].flatMap(lookAtRail);
    const onRails = rails.map((said) => ({ name, size: sizeOf(one), sample, ...(given && { picture: i }), ...said }));
    const onCards = cardsIn(host).flatMap((card) => {
      const where = given && { picture: i, card: card.getAttribute("data-card") ?? undefined };
      const found = [...look(card), ...(late.get(card) ?? []), ...(given ? emptyIn(card) : [])];
      return found.map((said) => ({ name, size: sizeOf(one), sample, ...where, ...said }));
    });
    return [...onCards, ...onRails];
  });
}

const first = made.flat()[0];
const inAll = (all: Pick<Problem, "what" | "of">[], name: string): Said[] =>
  all.map((said) => ({ name, size: "", sample: SAMPLES[0], ...said }));

/** For the tests: this is one theme, and one widget or one screen. */
async function drawAsked(): Promise<Said[]> {
  show();
  const [hosts, late] = await ready(made.flat());
  return [
    ...inAll(
      outfitsNow()
        .slice(-1)
        .flatMap((outfit) => (outfit ? ofTheme(outfit) : [])),
      "theme",
    ),
    ...saidOf(hosts, late),
  ];
}

/** For the command. */
async function drawGiven(about: string | undefined): Promise<Said[]> {
  const slow = about ? await slowIn(await themeOf({ use: about })) : [];
  at(PICTURE);
  show();
  const [hosts, late] = await ready(made.flat());
  const said = saidOf(hosts, late).filter(({ what }) => !(about && what === "not drawn"));
  if (made.flat().some(({ effects }) => effects)) {
    at("the effects");
    await watched(hosts);
  }
  const effects = [...new Set(heard)].flatMap((line) => {
    const [, of] = /^[^ ]+: ((?:The effect "|Effect "|The effects can't).*)$/.exec(line) ?? [];
    return of ? [{ what: "effect" as const, of }] : [];
  });
  // Its effects are drawn, though the engine counts them among what isn't yet.
  // A widget is drawn in themes that were looked at by themselves. A screen can name one that isn't here.
  const worn = about || first.page ? outfitsNow().slice(0, 1) : [];
  const themed = worn.flatMap((one) => (one ? ofTheme(one) : [])).filter(({ of }) => !of.startsWith("effects "));
  const drawnIn = window.layouts.map((of) => ({ what: "layout" as const, of }));
  return [...inAll([...slow, ...effects, ...themed, ...drawnIn], "theme"), ...said];
}

/** Milliseconds the effects are looked at, from when they last began. One that hangs is given more and more time, and stopped after 2.6 s. */
const WATCHED = 4000;
/** Until they are there at all. */
const PATIENCE = 12_000;

/** Lets the effects run. When one is stopped for being silent the others begin again, on other canvases. */
async function watched(hosts: Element[]) {
  const canvases = () => hosts.flatMap((host) => [...(host.shadowRoot?.querySelectorAll("canvas[data-layer]") ?? [])]);
  const isOff = () => outfitsNow().every((outfit) => (outfit?.whole.effects?.made.own ?? []).length === 0);
  let [known, since]: [Element[], number] = [[], performance.now()];
  for (;;) {
    await frame();
    const [now, at] = [canvases(), performance.now()];
    if (now.length !== known.length || now.some((one, i) => one !== known[i])) [known, since] = [now, at];
    const isOver = known.length === 0 && heard.some((line) => /The effect|Effect "/.test(line));
    if (isOff() || isOver || at - since > (known.length > 0 ? WATCHED : PATIENCE)) return;
  }
}

/** One widget, for a sweep. */
const sized = (widget: string, size: Picture["size"], theme: ThemeChoice, settings: Record<string, unknown>) => {
  const picture: Picture = {
    name: widget,
    size,
    sample: "usual",
    screen: alone(widget, size, theme, "usual", settings),
  };
  return { ...madeOf(picture), layout: layoutOf(picture) };
};

if (given?.sweep) tell(sweep(given.sweep, sized, ready));
else {
  window.pictures = given ? drawGiven(given.about) : drawAsked();
  if (given) tell(window.pictures);
}
