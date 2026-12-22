import { button, LONG } from "../made-up.mjs";

const window = "settings";
const has = (words) => (p) => p.getByText(words).first();
const isThere = (title) => (p) => p.getByRole("heading", { name: title, exact: true });
/** A group as it is, each with a setting that isn't the usual one. */
const group = (at, title, more = {}) => ({ name: at, window, at, until: isThere(title), ...more });
const settings = {
  format: 1,
  start: { tray: false },
  look: { zoom: 110 },
  units: { temperature: "F", clock: "12", week: "sunday", date: "en-US" },
  network: {
    names: [
      "desk.lan",
      `${LONG.toLowerCase()
        .replaceAll(/[^a-z]+/g, "-")
        .slice(0, 80)}.lan`,
    ],
    pages: ["http://192.168.1.20:8123", "https://pictures.lan"],
    data: { address: "http://192.168.1.20:39210" },
  },
  safety: { stream: true },
};
const written = { "/api/files/settings": settings };
/** Whatever this PC is called. */
const network = { port: 3932, others: false, pc: "LIVING-ROOM", usual: 3932 };
const answers = { ...written, "/api/network": network };
const lines = [
  "2026-12-22 18:00:01 the server is there, at port 3932",
  "2026-12-22 18:00:03 weather: the forecast can't be read: the connection was closed before the answer was whole",
  ...Array.from({ length: 40 }, (_, i) => `2026-12-22 18:01:${String(i + 10)} GET /api/files/{kind}/{id} 200 1 ms`),
];
const status = (own) => ({ ...own, data: { ...own.data, folder: "C:\\Users\\you\\AppData\\Local\\Sidegrid" } });
const typed = (words) => (p) => p.getByRole("searchbox").fill(words);

export const states = [
  group("start", "Start", { answers }),
  group("look", "Look", { answers }),
  group("units", "Units and time", { answers }),
  group("network", "Network", { answers }),
  group("network", "Network", {
    name: "others",
    answers,
    act: async (p) => {
      await p.getByRole("switch", { name: "Let other devices connect" }).click();
      await p.getByRole("textbox", { name: "Port" }).fill("4000");
      await p.keyboard.press("Enter");
      await button(p, "Leave it as it is").scrollIntoViewIfNeeded();
    },
  }),
  group("network", "Network", {
    name: "taken",
    answers,
    act: async (p) => {
      await p.route("**/api/network", (route) =>
        route.fulfill({
          status: 409,
          json: {
            error: {
              code: "taken",
              say: "It stays at port 3932: another program has port 4000. Close that program, or choose another port.",
            },
          },
        }),
      );
      await p.getByRole("textbox", { name: "Port" }).fill("4000");
      await p.keyboard.press("Enter");
      await button(p, "Move to port 4000").click();
      await p.getByRole("alert").scrollIntoViewIfNeeded();
    },
  }),
  group("safety", "Safety", { answers }),
  group("trouble", "Troubleshoot", {
    answers: { ...answers, "/api/logs/server": { lines }, "/api/status": status },
    act: (p) => has("System: ")(p).waitFor(),
  }),
  group("about", "About", { answers }),
  group("about", "About", {
    name: "licences",
    answers,
    act: async (p) => {
      await button(p, "Show all licences").click();
      await p.getByRole("region", { name: "Licences" }).waitFor();
    },
  }),
  group("about", "About", {
    name: "news",
    answers,
    act: async (p) => {
      await button(p, "Read what is new").click();
      await has("Sidegrid is written anew")(p).waitFor();
    },
  }),
  group("start", "Start", { name: "search", answers, act: typed("display") }),
  group("start", "Start", { name: "nothing", answers, act: typed("a word that nobody wrote") }),
  group("start", "Start", {
    name: "marked",
    answers,
    act: async (p) => {
      await typed("fahrenheit")(p);
      await p.keyboard.press("Enter");
      await isThere("Units and time")(p).waitFor();
    },
  }),
  group("network", "Network", {
    name: "gone",
    answers,
    act: async (p) => {
      await p.route("**/api/**", (route) => route.abort());
      await p.getByRole("textbox", { name: "Address of the sensor program" }).fill("192.168.1.21");
      await p.keyboard.press("Enter");
      await has("The server doesn't answer. What you change")(p).waitFor();
      await has("It is asked again and again.")(p).waitFor();
    },
  }),
  group("network", "Network", {
    name: "nowhere",
    answers,
    act: async (p) => {
      await p.route("**/api/**", (route) => route.abort());
      await p.getByRole("textbox", { name: "Address of the sensor program" }).fill("192.168.1.21");
      await p.keyboard.press("Enter");
      await p.evaluate(() => {
        const detail =
          'port 3932 is in use by example.exe. Close it, or set "port" under "network" in state/settings.json.';
        dispatchEvent(new CustomEvent("sidegrid-wrong", { detail }));
      });
      await has("Port 3932 is in use")(p).waitFor();
    },
  }),
  ...["moved", "too-late"].map((name) =>
    group("network", "Network", {
      name,
      answers,
      act: async (p) => {
        // The port before still takes what is saved, or not any more.
        const status = name === "moved" ? 421 : 404;
        await p.route("**/api/status", (route) => route.fulfill({ status, json: {} }));
        await p.getByRole("textbox", { name: "Port" }).fill("4000");
        await p.keyboard.press("Enter");
        await button(p, "Leave it as it is").waitFor();
        await p.evaluate(() => dispatchEvent(new CustomEvent("sidegrid-moved", { cancelable: true, detail: 4000 })));
        await p.getByRole("dialog").waitFor();
      },
    }),
  ),
  group("units", "Units and time", {
    name: "broken",
    answers: { "/api/files/settings": { refuses: { code: "broken", say: "It is no JSON: line 4 has no end" } } },
    until: has("The settings can't be read"),
  }),
  group("look", "Look", {
    name: "aside",
    answers: {
      "/api/files/settings": { format: 1 },
      "/api/status": (own) => ({
        ...own,
        data: {
          ...own.data,
          aside: [
            {
              file: "state/settings.json",
              why: "It is no JSON: line 4 has no end",
              now: "state/set-aside/2026-12-22 18-00-01 settings.json",
            },
          ],
        },
      }),
    },
    until: has("Your settings couldn't be read"),
  }),
];
