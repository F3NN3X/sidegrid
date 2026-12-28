import { button, LONG, range, text } from "../made-up.mjs";

const may = [
  { say: "Reads your sensors." },
  { say: "Asks box.example for its state.", more: "GET https://box.example/state" },
];
const named = (title) => ({ id: title.toLowerCase().replace(/[^a-z]+/g, "-"), title });
const inside = ({ plugin = false, widgets = [], themes = [], screens = [] }) => ({
  plugin,
  widgets: widgets.map(named),
  themes: themes.map(named),
  screens: screens.map(named),
});
const installed = (id, title, more = {}) => ({
  id,
  title,
  version: "1.2.0",
  author: "acme",
  state: "ok",
  kept: false,
  may,
  shared: false,
  needs: [],
  inside: inside({ widgets: ["Box", "Box, small"] }),
  ...more,
});
const packages = [
  installed("acme.box", "Box", {
    license: "MIT",
    credits: ["Barlow, OFL-1.1. Copyright 2017 The Barlow Project Authors", "Panel pictures by Somebody, CC-BY-4.0"],
    inside: inside({ plugin: true, widgets: ["Box", "Box, small"], themes: ["Steel"] }),
  }),
  installed("acme.tile", "Tile", { may: [] }),
  installed("acme.wall", "Wall", {
    state: "changed",
    say: "Its files were changed. It isn't used until you look at it.",
    needs: [{ id: "acme.box", title: "Box", version: "1.0.0", state: "ok" }],
  }),
  installed("acme.rack", "Rack", {
    inside: inside({ screens: ["Rack", "Rack, upright"], widgets: range(9).map((i) => `Shelf ${i + 1}`) }),
    needs: [
      { id: "acme.nas", title: "acme.nas", version: "2.0.0", state: "missing" },
      { id: "acme.box", title: "Box", version: "1.4.0", state: "older" },
    ],
  }),
  installed("shared.garden-1a2b3c4d", "Garden", {
    author: "Somebody",
    version: "1.0.0",
    may: [],
    shared: true,
    inside: inside({ screens: ["Garden"] }),
  }),
];
const uses = {
  uses: [
    { kind: "screens", id: "desk", title: "Desk", pages: ["Main", "Music"] },
    { kind: "widgets", id: "own", title: "Own box" },
  ],
  unsure: [],
};
const offer = {
  offer: "one",
  id: "acme.box",
  title: "Box",
  version: "1.3.0",
  author: "acme",
  about: "Shows how the box is doing.",
  ask: "hold",
  code: true,
  asks: may,
  inside: inside({ plugin: true, widgets: ["Box", "Box, small"] }),
  others: [],
  before: { version: "1.2.0", author: "someone else" },
  kept: { delete: false, title: "Box", author: "someone else" },
};

/** From Themely, with what it needs. */
const signed = {
  ...offer,
  id: "acme.hall",
  title: "Hall",
  ask: "yes",
  signed: true,
  publisher: "acme",
  code: false,
  moves: true,
  before: undefined,
  kept: undefined,
  inside: inside({ screens: ["Hall"] }),
  needed: [
    { id: "acme.box", title: "Box", version: "1.4.0", author: "acme", publisher: "acme", moves: false, asks: may },
    {
      id: "acme.tile",
      title: "Tile",
      version: "1.3.0",
      author: "acme",
      publisher: "acme",
      moves: false,
      asks: [may[0]],
      before: { version: "1.4.0", author: "someone else", older: true },
      leaves: ["Hall"],
      kept: { title: "Tile", author: "someone else", delete: true },
    },
  ],
};

/** One on Themely. */
const listed = (id, title, { shown, ...more } = {}) => ({
  id,
  title,
  publisher: id.split(".")[0],
  verified: true,
  kinds: ["widgets"],
  version: "1.3.0",
  size: 73_972,
  moves: false,
  may,
  needs: [],
  reviewed: "person",
  ...more,
  shown: shown === null ? undefined : { ...shelf, ...shown },
});
const shelf = {
  about: "Shows how the box is doing, on one card or on four.",
  description: "Add your box under Data sources, and its cards fill by themselves.\n\nWorks with every box since 2019.",
  tags: ["server", "home"],
  url: "https://themely.dev/product/box",
  icon: "https://storage.themely.dev/icon.png",
  pictures: range(3).map((i) => `https://storage.themely.dev/${i}.png`),
  author: "Acme & daughters",
  authorUrl: "https://themely.dev/authors/acme",
  price: { amount: 0, currency: "USD" },
  rating: { average: 4.5, count: 12 },
  downloads: 3400,
  released: "2027-01-10T12:00:00Z",
  changes: range(5).map((i) => ({
    version: `1.${3 - (i % 3)}.${i}`,
    text: "Says when a fan stands still.",
    at: `2027-01-0${9 - i}T12:00:00Z`,
  })),
};
const market = {
  asked: Date.UTC(2027, 0, 10, 12),
  old: false,
  packages: [
    listed("acme.box", "Box", { kinds: ["plugin", "widgets", "themes"] }),
    listed("acme.tile", "Tile", { version: "1.2.0", shown: { downloads: 1, rating: undefined, pictures: [] } }),
    listed("acme.wall", "Wall", { version: "1.2.0", kinds: ["screens"] }),
    listed("acme.hall", "Hall", {
      kinds: ["screens"],
      needs: [{ id: "acme.box", title: "Box", version: "1.3.0" }],
      reviewed: "program",
    }),
    listed("acme.bare", "Bare", { verified: false, may: [], shown: null }),
    listed("acme.steel", "Steel", { kinds: ["themes", "widgets"], tries: true, moves: true, may: [] }),
    listed("acme.holo", "Holo", {
      kinds: ["themes"],
      moves: true,
      may: [],
      shown: { price: { amount: 4.5, currency: "USD" }, about: "Blue light on glass.", tags: ["dark"] },
    }),
    listed("acme.later", "Later", { sidegrid: "2.3.0", kinds: ["themes"] }),
    listed("acme.long", LONG, {
      publisher: "somebody-with-a-very-long-name-on-themely",
      shown: { about: LONG.repeat(4) },
    }),
  ],
};
const there = {
  "/api/packages": {
    packages: [
      ...packages.map((own) =>
        own.id === "acme.wall"
          ? {
              ...own,
              state: "pulled",
              version: "1.3.0",
              say: "Taken back by Themely, so it isn't used: Lost its connection.",
            }
          : own,
      ),
    ],
  },
  "/api/market": market,
};
/** How the installed ones stand to what is on Themely. */
const updates = {
  looking: false,
  current: false,
  waits: 1,
  stopped: 0,
  asked: market.asked,
  packages: [
    { id: "acme.box", state: "asks", version: "1.3.0", say: "Update paused. Review the new permissions." },
    { id: "acme.tile", state: "own", say: "Installed files don't match the signed release. Automatic updates paused." },
    { id: "acme.wall", state: "newest" },
    {
      id: "acme.rack",
      state: "failed",
      version: "1.4.0",
      say: "Rack couldn't be installed: another program holds its files. Try again later.",
    },
  ],
  done: [
    { id: "acme.hall", title: "Hall", before: "1.2.0", version: "1.3.0", at: market.asked },
    { id: "acme.long", title: LONG, before: "1.2.0", version: "1.2.1", at: market.asked },
  ],
};
const fine = {
  ...updates,
  current: true,
  waits: 0,
  packages: packages.map(({ id }) => ({ id, state: "newest" })),
  done: [],
};
const UPDATES = "/api/market-updates";
const isFine = { "/api/packages": { packages: packages.filter(({ state }) => state === "ok") } };
there[UPDATES] = updates;
const unvouched =
  "Themely doesn't vouch for it any more, so it isn't used. Themely's statement about this package is signed with the key B7BA54989BC80C16, which Themely took back: It was lost.";

/** Chooses one of the tiles. */
const choose = (id) => (p) => p.locator(`[data-package="${id}"]`).click();
const one = (id) => ({ answers: there, until: text("Hall"), act: choose(`acme.${id}`) });
/** The same with an account there. */
const account = {
  state: "in",
  packages: [],
  back: [],
  asked: Date.UTC(2027, 0, 10, 12),
  library: { favorites: ["acme.steel", "acme.long", "acme.hall", "acme.gone"], downloads: ["acme.tile", "acme.box"] },
};
/** One of the lists beside the search. */
const list = (name, more, act) => ({
  answers: withAccount(more),
  until: text("Hall"),
  act: async (p) => {
    await p.getByRole("radio", { name }).click();
    await act?.(p);
  },
});
const lists = (favorites, downloads) => ({ library: { favorites, downloads } });
const withAccount = (more) => ({ ...there, "/api/market-account": { ...account, ...more } });
const waiting = {
  state: "out",
  packages: [],
  back: [],
  signIn: { code: "BCDF-7GHJ", page: "https://themely.dev/device", until: Date.UTC(2027, 0, 10, 12) },
};
const paid = (more) => ({ answers: withAccount(more), until: text("Hall"), act: choose("acme.holo") });
/** Opens the account by its button in the corner. */
const opened = (more, name) => ({
  answers: withAccount(more),
  until: text("Hall"),
  act: (p) => button(p, name).click(),
});
/** Holo is here, in an older version. */
const withHolo = (more) => ({
  ...withAccount(more),
  "/api/packages": {
    packages: [...packages, installed("acme.holo", "Holo", { inside: inside({ themes: ["Holo"] }) })],
  },
});
const away = "Themely can't be reached now. Try again later.";
const old = { ...there, "/api/market": { ...market, old: true } };

const INSTALLED = "marketplace/installed";

/** What is tried: a theme, and a widget that says long things. */
const steel = {
  format: 1,
  title: "Steel",
  colors: { screen: "#1b2430", card: "#27384a", text: "#e8f1f8", accent: "#7fd1ff" },
  styles: { card: { box: { corners: "cut 14", line: "accent/40" } } },
};
const plate = {
  format: 1,
  title: "Plate",
  icon: "cpu",
  size: { usual: { width: 360, height: 220 } },
  view: {
    col: [{ heading: "Processor", icon: "cpu" }, { number: "cpu.load", size: "XXL", grow: 1 }, { bar: "cpu.load" }],
  },
};
const tried = (more) => ({
  key: "one",
  id: "acme.steel",
  title: "Steel",
  version: "1.3.0",
  publisher: "acme",
  themes: [{ name: "acme.steel/steel", doc: steel }],
  widgets: [{ name: "acme.steel/plate", doc: plate }],
  ...more,
});
const worn = {
  version: "",
  theme: steel,
  options: {},
  drawings: {},
  icons: {},
  effects: {},
  fonts: [],
  images: [],
  left: [],
};
const own = (id, at) => ({ id, widget: `sidegrid/${id}`, at });
/** The page it is seen on, with a background of its own. */
const page = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  background: { color: "#40305a" },
  pages: [
    {
      id: "main",
      title: "Main",
      cards: [
        own("clock", [0, 0, 4, 3]),
        own("glance", [4, 0, 8, 2]),
        own("system", [4, 2, 8, 4]),
        own("cpu", [0, 3, 4, 3]),
      ],
    },
  ],
};
const ASK_TRY = "/api/market/acme.steel/try";
const trying = (name, says, until, more) => ({
  name,
  at: "marketplace/try/acme.steel",
  answers: {
    ...there,
    "/api/market-try/one": tried(),
    "/api/market-try/one/themes/acme.steel/steel": worn,
    [ASK_TRY]: says,
    // It is seen on this screen alone, whichever the other states have saved.
    "/api/parts": (parts) => ({
      ...parts,
      screens: [
        ...parts.screens.filter(({ name }) => !name.startsWith("mine/")),
        { name: "mine/desk", version: "1", files: [], doc: page },
      ],
    }),
    // A newer one came out meanwhile.
    "/api/market/acme.steel/offer": {
      ...signed,
      id: "acme.steel",
      title: "Steel",
      version: "1.3.1",
      asks: [],
      needed: undefined,
      inside: inside({ themes: ["Steel"], widgets: ["Plate"] }),
    },
  },
  until,
  ...more,
});
const drawn = (p) =>
  p.locator('.host [data-card="clock"] .body[data-fitted], .host [data-card="one"] .body[data-fitted]').first();
const settle = (p) => p.waitForTimeout(1200);

/** The other two ways the installed ones are shown. The first is the grid. */
const shownAs = (name) => (p) => p.getByRole("radio", { name, exact: true }).click();
const asDetails = shownAs("Details");
const inFolder = async (p, folder) => {
  await button(p, "Install from folder…").click();
  await p.getByLabel("Package folder").fill(folder);
  await button(p, "Review").click();
};

/** Forty of them, as somebody has who tries much: each has something to be drawn, and some wait for the user. */
const TINTS = ["#1b2430 #7fd1ff", "#2b1a2e #ff8ad1", "#16261c #7be0a0", "#2e2416 #ffc46b", "#f1efe9 #b3432b"];
const WIDGETS = ["cpu", "memory", "clock", "month", "gpu", "time-rings"];
const NAMES = "Harbour Copper Meadow Lantern Orchard Granite Tide Ember Willow Comet".split(" ");
const WORDS = ["", "Night", "Panel", "Two"];
const theme = (i) => {
  const [screen, accent] = TINTS[(i >> 2) % TINTS.length].split(" ");
  const isLight = screen.startsWith("#f");
  return {
    ...steel,
    colors: { screen, card: isLight ? "#ffffff" : `${accent}22`, text: isLight ? "#2a2622" : "#eef3f7", accent },
  };
};
const forty = range(40).map((i) => {
  const title = i === 13 ? LONG : `${NAMES[i % 10]} ${WORDS[i >> 3] ?? "Clock"}`.trim();
  const has = [
    { themes: [title] },
    { widgets: ["Load", "Memory", "Drives"].slice(0, 1 + (i % 3)) },
    { screens: [title], widgets: ["Wall"] },
    { plugin: true, widgets: ["State", "Queue"] },
  ][i % 4];
  const more = {
    9: { state: "pulled", say: "Taken back by Themely, so it isn't used: Lost its connection." },
    22: { state: "changed", say: "Its files were changed. It isn't used until you look at it." },
    37: { shared: true, author: "Somebody", version: "1.0.0" },
    38: { shared: true, author: "Somebody", version: "1.0.0" },
  }[i];
  const author = ["acme", "north-works", "somebody-with-a-very-long-name-on-themely", "lumen"][(i >> 1) % 4];
  return installed(`acme.p${i}`, title, { version: `1.${i % 5}.0`, author, inside: inside(has), ...more });
});
const addForty = (parts) => {
  const { doc: screen } = parts.screens.find(({ name }) => name === "sidegrid/pc") ?? parts.screens[0];
  const part = (name, doc) => ({ name, version: "1", files: [], doc });
  const of = (n) => forty.filter((_, i) => i % 4 === n).map(({ id }, i) => [id, i * 4 + n]);
  const widget = (i) => parts.widgets.find(({ name }) => name === `sidegrid/${WIDGETS[(i >> 2) % WIDGETS.length]}`).doc;
  return {
    ...parts,
    themes: [...parts.themes, ...of(0).map(([id, i]) => part(`${id}/own`, theme(i)))],
    widgets: [...parts.widgets, ...of(1).map(([id, i]) => part(`${id}/own`, widget(i)))],
    screens: [...parts.screens, ...of(2).map(([id]) => part(`${id}/own`, screen))],
  };
};
const much = {
  "/api/packages": { packages: forty },
  "/api/parts": addForty,
  "/api/market": { ...market, packages: [] },
  [UPDATES]: {
    ...updates,
    done: [],
    packages: [
      { id: "acme.p4", state: "asks", version: "1.5.0", say: "Update paused. Review the new permissions." },
      { id: "acme.p6", state: "newer", version: "1.9.0" },
    ],
  },
  ...Object.fromEntries(
    forty.flatMap(({ id }, i) => (i % 4 === 0 ? [[`/api/themes/${id}/own`, { ...worn, theme: theme(i) }]] : [])),
  ),
};
/** What can be seen of them is drawn. */
const settled = (p) => p.waitForTimeout(2500);
const forTheForty = (name, act) => ({
  name,
  at: INSTALLED,
  answers: much,
  until: text("Harbour"),
  act: async (p) => {
    await act?.(p);
    await settled(p);
  },
  open: settled,
});

export const states = [
  { name: "all", answers: there, until: text("Hall") },
  { name: "one", ...one("hall") },
  { name: "newer", ...one("box") },
  { name: "here", ...one("tile") },
  { name: "taken-back", ...one("wall") },
  { name: "bare", ...one("bare") },
  { name: "can-try", ...one("steel") },
  trying("try-coming", "waits", text("Downloading Steel"), { files: { "screens/desk": page } }),
  trying("try-not", { refuses: { status: 503, code: "away", say: away } }, text("Preview unavailable for Steel")),
  trying("try-theme", tried(), drawn, { act: settle }),
  trying("try-theme-back", tried(), drawn, {
    act: async (p) => {
      await p.getByLabel("Keep my background").uncheck();
      await settle(p);
    },
  }),
  trying("try-keep-newer", tried(), drawn, {
    act: async (p) => {
      await button(p, "Install…").click();
      await p.getByText("You tried 1.3.0. This is 1.3.1.").waitFor();
    },
  }),
  trying("try-widget", tried({ themes: [] }), drawn, { act: settle }),
  trying("try-widget-now", tried(), drawn, {
    act: async (p) => {
      await p.getByLabel("Item to preview").selectOption({ label: "Widget Plate" });
      await p.getByRole("radio", { name: "Live data" }).click();
      await settle(p);
    },
  }),
  trying("try-long", tried({ title: LONG, publisher: "somebody-with-a-very-long-name-on-themely" }), drawn, {
    act: settle,
  }),
  { name: "paid", ...one("holo") },
  { name: "paid-not", ...paid() },
  { name: "paid-bought", ...paid({ packages: ["acme.holo"] }) },
  { name: "paid-back", ...paid({ back: ["acme.holo"] }), answers: withHolo({ back: ["acme.holo"] }) },
  { name: "paid-again", ...paid({ state: "again", packages: ["acme.holo"] }) },
  { name: "paid-away", ...paid({ say: "Themely can't be reached now. Try again later." }) },
  {
    name: "installed-paid-back",
    at: "marketplace/installed/acme.holo",
    answers: withHolo({ back: ["acme.holo"] }),
    until: (p) => p.getByText("Refunded"),
  },
  {
    name: "account-buy",
    ...paid({ state: "out", asked: undefined, library: undefined }),
    act: async (p) => {
      await choose("acme.holo")(p);
      await button(p, "Buy on Themely for $4.50").click();
    },
  },
  { name: "account-out", ...opened({ state: "out", library: undefined }, "Sign in to Themely") },
  { name: "account-code", ...opened(waiting, "Sign in to Themely") },
  {
    name: "account-no",
    ...opened({ state: "out", library: undefined, say: "Code expired. Request a new one." }, "Sign in to Themely"),
  },
  {
    name: "account",
    ...opened({ packages: ["acme.holo", "acme.long", "acme.box", "acme.gone"] }, "Signed in to Themely"),
  },
  { name: "account-nothing", ...opened({}, "Signed in to Themely") },
  { name: "account-again", ...opened({ state: "again" }, "Sign in to Themely again") },
  { name: "account-narrow", ...opened({ library: undefined, noLibrary: true }, "Sign in to Themely again") },
  { name: "favourites", ...list("Favourites", {}, choose("acme.steel")) },
  { name: "favourites-none", ...list("Favourites", lists([], [])) },
  { name: "favourites-gone", ...list("Favourites", lists(["acme.gone"], [])) },
  { name: "favourites-again", ...list("Favourites", { library: undefined, noLibrary: true }) },
  { name: "favourites-unknown", ...list("Favourites", { library: undefined }) },
  {
    name: "favourites-search-none",
    ...list("Favourites", {}, (p) => p.getByLabel("Search the Marketplace").fill("nothing like that")),
  },
  { name: "downloads", ...list("My downloads", {}) },
  { name: "downloads-none", ...list("My downloads", lists([], [])) },
  { name: "bought", ...list("Purchases", { packages: ["acme.holo", "acme.long"] }) },
  { name: "bought-none", ...list("Purchases", {}) },
  { name: "unfit", ...one("later") },
  { name: "long", ...one("long") },
  {
    name: "picture",
    answers: there,
    until: text("Hall"),
    act: async (p) => {
      await choose("acme.hall")(p);
      await button(p, "Enlarge image").click();
      await button(p, "Next").click();
    },
  },
  {
    name: "search-none",
    answers: there,
    until: text("Hall"),
    act: (p) => p.getByLabel("Search the Marketplace").fill("nothing like that"),
  },
  {
    name: "kind-none",
    at: "marketplace/plugin",
    answers: { ...there, "/api/market": { ...market, packages: [market.packages[1]] } },
    until: text("No packages in this category yet"),
  },
  { name: "away", answers: { ...there, "/api/market": { ...market, say: away } }, until: text(away) },
  {
    name: "away-empty",
    answers: { ...there, "/api/market": { packages: [], old: false, say: away } },
    until: text(away),
  },
  {
    name: "nothing-yet",
    answers: { ...there, "/api/market": { packages: [], old: false } },
    until: text("No packages yet"),
  },
  { name: "old", answers: old, until: text("Hall"), act: choose("acme.hall") },
  { name: "sent-missing", at: "marketplace/acme.nas", answers: there, until: text("Hall") },
  {
    name: "forty",
    answers: {
      ...there,
      "/api/market": {
        ...market,
        packages: range(40).map((i) => listed(`acme.p${i}`, i % 7 ? `Package ${i}` : `${LONG} ${i}`)),
      },
    },
    until: text("Package 1"),
  },
  {
    name: "install",
    answers: { ...there, "/api/market/acme.hall/offer": signed },
    until: text("Hall"),
    act: async (p) => {
      await choose("acme.hall")(p);
      await button(p, "Install").click();
      await p.getByRole("region", { name: "Install Hall" }).waitFor();
    },
  },
  {
    name: "install-not",
    answers: { ...there, "/api/market/acme.hall/offer": { refuses: { status: 503, code: "away", say: away } } },
    until: text("Hall"),
    act: async (p) => {
      await choose("acme.hall")(p);
      await button(p, "Install").click();
      await p.getByRole("alert").waitFor();
    },
  },
  {
    name: "installed-updates",
    at: INSTALLED,
    answers: there,
    until: text("Update history"),
    act: async (p) => {
      await asDetails(p);
      await p.getByText("Update history").click();
    },
  },
  {
    name: "installed-current",
    at: INSTALLED,
    answers: { ...there, ...isFine, "/api/market": { ...market, packages: [] }, [UPDATES]: fine },
    until: text("Everything is up to date."),
  },
  {
    name: "installed-looking",
    at: INSTALLED,
    answers: { ...there, ...isFine, [UPDATES]: { ...fine, looking: true, current: false } },
    until: text("Checking for updates…"),
  },
  {
    name: "installed-away",
    at: INSTALLED,
    answers: { ...there, ...isFine, [UPDATES]: { ...fine, current: false, say: away } },
    until: text(away),
  },
  {
    name: "installed-off",
    at: INSTALLED,
    answers: {
      ...there,
      [UPDATES]: { ...fine, current: false, stopped: 2 },
      "/api/packages": {
        packages: [
          { ...packages[0], state: "unvouched", say: unvouched },
          { ...packages[1], state: "pulled", say: "Taken back by Themely, so it isn't used: Lost its connection." },
        ],
      },
    },
    until: text("Disabled · unverified"),
    act: asDetails,
  },
  {
    name: "unvouched",
    answers: { ...there, "/api/packages": { packages: [{ ...packages[0], state: "unvouched", say: unvouched }] } },
    until: text("Hall"),
    act: choose("acme.box"),
  },
  {
    name: "installed-newer",
    at: "marketplace/installed",
    answers: there,
    until: text("Approval required"),
    act: choose("acme.box"),
  },
  {
    name: "installed-empty",
    at: INSTALLED,
    answers: { "/api/packages": { packages: [] } },
    until: text("Nothing is installed yet"),
  },
  {
    name: "installed",
    at: INSTALLED,
    answers: {
      "/api/packages": { packages },
      "/api/packages/acme.box/uses": uses,
      "/api/packages/acme.tile/uses": uses,
    },
    until: text("Wall"),
    act: async (p) => {
      await asDetails(p);
      await p.getByText("Permissions").first().click();
      await p.getByText("Used in").first().click();
      await button(p.getByRole("row", { name: "Tile" }), "Remove Tile").click();
    },
  },
  {
    name: "installed-asked",
    at: "marketplace/installed/acme.rack",
    answers: { "/api/packages": { packages } },
    until: text("Rack"),
  },
  {
    name: "shared",
    at: "marketplace/installed/shared.garden-1a2b3c4d",
    answers: { "/api/packages": { packages } },
    until: text("Rack"),
  },
  {
    name: "asked-missing",
    at: "marketplace/installed/acme.nas",
    answers: { "/api/packages": { packages } },
    until: text("Rack"),
  },
  forTheForty("installed-much"),
  forTheForty("installed-much-list", shownAs("List")),
  forTheForty("installed-much-details", asDetails),
  forTheForty("installed-much-one", (p) => p.locator('[data-package="acme.p26"]').click()),
  forTheForty("installed-much-list-one", async (p) => {
    await shownAs("List")(p);
    await p.locator('[data-package="acme.p13"]').click();
  }),
  forTheForty("installed-much-remove", async (p) => {
    await p.locator('[data-package="acme.p9"]').click();
    await button(p, "Remove Comet Night").click();
  }),
  forTheForty("installed-much-kind", async (p) => {
    await p.getByRole("radio", { name: "Themes 10" }).click();
    await p.getByLabel("Sort by").selectOption("kind");
  }),
  {
    name: "installed-single",
    at: INSTALLED,
    answers: { "/api/packages": { packages: [packages[0]] } },
    until: text("Box"),
  },
  {
    name: "installed-search-none",
    at: INSTALLED,
    answers: { "/api/packages": { packages } },
    until: text("Wall"),
    act: (p) => p.getByLabel("Search installed packages").fill("nothing like that"),
  },
  {
    name: "question",
    at: INSTALLED,
    answers: { "/api/packages": { packages }, "/api/package-folder": offer },
    until: text("Wall"),
    act: async (p) => {
      await inFolder(p, "C:\\made\\acme.box");
      await button(p, "Hold to replace").waitFor();
    },
  },
  {
    name: "signed",
    at: INSTALLED,
    answers: { "/api/packages": { packages }, "/api/package-folder": signed },
    until: text("Wall"),
    act: async (p) => {
      await inFolder(p, "C:\\made\\acme.wall");
      await button(p, "Install").waitFor();
    },
  },
  {
    name: "error",
    at: INSTALLED,
    answers: { "/api/packages": { packages: [] } },
    until: text("Nothing is installed yet"),
    act: async (p) => {
      await inFolder(p, "C:\\made\\nothing");
      await p.getByRole("alert").waitFor();
    },
  },
];
