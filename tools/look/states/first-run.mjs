import { button, LONG, text } from "../made-up.mjs";

const monitors = [
  { title: "Example 27", width: 2560, height: 1440, path: "made-up-1", main: true, shared: false },
  { title: "Example bar", width: 1920, height: 550, path: "made-up-2", main: false, shared: false },
];
/** Windows says of neither where it is, so no window can be on them. */
const unnamed = { monitors: monitors.map((one) => ({ ...one, path: "" })) };
/** The bar's display is a window there. */
const windowOnBar = {
  format: 1,
  displays: [{ id: "bar", title: "Example bar", kind: "window", monitor: "Example bar", path: "made-up-2" }],
};
const first = (earlier) => ({ first: true, earlier });
const answers = {
  // Never the 1.x, nor the monitors, of whoever runs this.
  "/api/first-start": first({
    title: "Sidegrid 1.4",
    folder: "C:\\Users\\you\\AppData\\Local\\example\\Dashboard",
    program: true,
    instead: false,
  }),
  "/api/monitors": { monitors },
  "/api/displays": { displays: [] },
  "/api/sensor-programs": {
    programs: [{ address: "http://127.0.0.1:5000", title: "Rust Panel 1.2", main: true, answers: true }],
  },
};
const readers = {
  "sensor-api": { state: "stopped", code: "not-found", say: "Neither answers." },
  clock: { state: "ok" },
};
const doing = [
  ["open", { connection: "made-up", version: 1, every: 10_000 }],
  ["sources", { full: true, sources: readers }],
  ["values", { at: 0, full: true, set: { now: Date.now() } }],
];
const noSensors = {
  "/api/live": { events: doing.map(([name, data]) => `event: ${name}\ndata: ${JSON.stringify(data)}\n\n`).join("") },
  "/api/sensor-programs": { programs: [] },
  "/api/files/settings": { format: 1 },
};
const display = (connections, more) => ({
  displays: [
    {
      ...{ id: "bar", title: "Example bar", connections, paired: true, page: "main", pages: [] },
      ...{ locked: false, brightness: 100, island: true, ...more },
    },
  ],
});
const counts = (some) => ({
  ...{ screens: some, widgets: some, themes: 0, files: 4 * some, displays: some, connections: some },
  ...{ changes: 0, alerts: 0, settings: some > 0 },
});
const backup = {
  ...{ name: "000001-20261222-180001-file", bytes: 4_400_000, made: "2026-12-20T18:00:01Z", why: "file" },
  ...{ program: "2.0.0", inside: counts(3), packages: [], left: [] },
};
const step = (p, at) => p.getByRole("heading", { name: `Step ${at} of 5` });
const state = (name, times, act, more) => ({
  name,
  isInApp: true,
  until: (p) => step(p, 1),
  answers: { ...answers, ...more },
  act: async (p) => {
    for (let at = 1; at <= times; at++) {
      await button(p, at === 1 ? "Begin" : "Next").click();
      await step(p, at + 1).waitFor();
    }
    await act?.(p);
  },
});
const drawn = (p) =>
  p
    .locator("label", { has: p.getByText("This PC", { exact: true }) })
    .locator(".host")
    .waitFor();
const earlier = (p) => p.getByText("was left alone").waitFor();
const bar = (p) => p.getByRole("radio", { name: "Example bar" }).check();

const replaced = {
  ...{ title: "Sidegrid 1.4", folder: "C:\\Users\\you\\AppData\\Local\\example\\Dashboard" },
  ...{ program: false, instead: true },
};
/** After everything was copied from the preview. */
const came = (name, network, program, before) => ({
  name,
  isInApp: true,
  until: (p) => p.getByRole("heading", { name: "What you made in the preview is here" }),
  answers: {
    ...answers,
    "/api/first-start": {
      ...{ first: false, earlier: before },
      came: { from: "C:\\Users\\you\\AppData\\Local\\example.preview\\v2", program },
    },
    "/api/network": { ...network, others: true, pc: "LIVING-ROOM", usual: 3922 },
    "/api/displays": {
      displays: [...display(1).displays, { ...display(0).displays[0], id: "tablet", title: "Kitchen tablet" }],
    },
  },
  act: (p) => p.getByRole("heading", { name: "The address" }).waitFor(),
});

export const states = [
  state("welcome", 0, earlier),
  state("welcome-gone", 0, earlier, {
    "/api/first-start": first({
      title: "InfoPanel Studio",
      folder: `C:\\Users\\${LONG}\\AppData\\Local\\example\\Dashboard`,
      program: false,
      instead: false,
    }),
  }),
  // The one that comes in the place of 1.x.
  state("welcome-instead", 0, earlier, { "/api/first-start": first(replaced) }),
  came("came", { port: 3932 }, true),
  came("came-moved", { port: 3922 }, false, replaced),
  came("came-long", { port: 3932 }, true, {
    ...replaced,
    folder: `C:\\Users\\${LONG}\\AppData\\Local\\example\\Dashboard`,
  }),
  state("welcome-again", 0, undefined, { "/api/first-start": { first: false } }),
  state(
    "welcome-backup",
    0,
    async (p) => {
      const file = { name: "a.zip", mimeType: "", buffer: Buffer.from("a") };
      await p.getByLabel("The file of a backup").setInputFiles(file);
      await p.getByRole("dialog").waitFor();
    },
    {
      "/api/backup-file": { name: backup.name },
      "/api/backups": { backups: [backup], now: counts(0) },
    },
  ),
  state("values", 1, (p) => text("Processor load")(p).waitFor()),
  state("values-none", 1, (p) => text("Start Rust Panel or InfoPanel on this PC.")(p).waitFor(), noSensors),
  state("values-form", 1, (p) => button(p, "Change where the sensors come from").click()),
  state("display", 2, bar),
  state("display-main", 2),
  // The bar has a window already: that display is taken.
  state("display-window", 2, bar, {
    "/api/first-start": { first: false },
    "/api/displays": display(1),
    "/api/files/displays": windowOnBar,
  }),
  // No window can be on it: its page is opened in the browser, as in a browser.
  state("display-no-window", 2, bar, { "/api/monitors": unnamed }),
  state("display-waits", 2, bar, { "/api/displays": display(0), "/api/monitors": unnamed }),
  state("display-on", 2, (p) => text("It is on.")(p).waitFor(), {
    "/api/displays": display(1),
    "/api/monitors": unnamed,
  }),
  state("display-refused", 2, (p) => button(p, "Open it").click(), {
    "/api/monitors": unnamed,
    "/api/pair": { refuses: { code: "full", say: "Too many wait to be paired. Try again in a few minutes." } },
  }),
  state("display-other", 2, (p) => p.getByRole("radio", { name: "Another device" }).click()),
  state(
    "display-let-in",
    2,
    async (p) => {
      await p.getByRole("radio", { name: "Another device" }).click();
      await button(p, "Let it in").click();
    },
    { "/api/files/settings": { format: 1, network: { others: true } } },
  ),
  // Opened again by who has some.
  state("display-more", 2, (p) => p.getByLabel("The new screen goes on").selectOption("tablet"), {
    "/api/first-start": { first: false },
    "/api/displays": {
      displays: [...display(1).displays, { ...display(0).displays[0], id: "tablet", title: LONG }],
    },
  }),
  state("display-later", 2, async (p) => {
    await p.getByRole("radio", { name: "Not now" }).click();
    await p.getByRole("radio", { name: "Another size" }).check();
  }),
  { ...state("start", 3), open: drawn },
  state("start-none", 3, (p) => p.getByRole("radio", { name: "Quiet clock" }).focus(), noSensors),
  state("start-gone", 3, async (p) => {
    await drawn(p);
    await p.route("**/api/files/screens/**", (route) => route.abort());
    await button(p, "Make it").click();
    await p.getByRole("alert").waitFor();
  }),
  state(
    "ready",
    3,
    async (p) => {
      // It is really made, and the display shows whatever it is called.
      let made;
      p.on("request", (request) => {
        made = /screens\/([^/]+)\/copy$/.exec(request.url())?.[1] ?? made;
      });
      await p.route("**/api/displays", (route) => route.fulfill({ json: display(1, { screen: `mine/${made}` }) }));
      await button(p, "Make it").click();
      await p.getByText("“This PC” is live on Example bar.").waitFor();
      await p.locator(".host").first().waitFor();
    },
    { "/api/displays": display(1) },
  ),
  state("ready-nothing", 3, (p) => button(p, "Skip").click()),
];
