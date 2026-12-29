import { button, games, LONG, programs } from "../made-up.mjs";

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
const allowed = programs["/api/files/settings"];
const withGames = {
  ...answers,
  ...programs,
  "/api/files/settings": { ...allowed, games, safety: { ...allowed.safety, commands: true, games: true } },
};
const lines = [
  "2026-12-22 18:00:01 the server is there, at port 3932",
  "2026-12-22 18:00:03 weather: the forecast can't be read: the connection was closed before the answer was whole",
  ...Array.from({ length: 40 }, (_, i) => `2026-12-22 18:01:${String(i + 10)} GET /api/files/{kind}/{id} 200 1 ms`),
];
const counts = (screens, more = {}) => ({
  screens,
  widgets: 2,
  themes: 1,
  files: 14,
  displays: 2,
  connections: 3,
  changes: 1,
  alerts: 6,
  settings: true,
  ...more,
});
const backup = (name, made, why, more = {}) => ({
  name,
  bytes: 4_400_000,
  made,
  why,
  program: "2.0.0",
  inside: counts(4),
  packages: [{ id: "acme.lamps", title: "Lamps", here: true }],
  left: [],
  ...more,
});
const none = {
  screens: 0,
  widgets: 0,
  themes: 0,
  files: 0,
  displays: 0,
  connections: 0,
  changes: 0,
  alerts: 0,
  settings: false,
};
const backups = {
  "/api/backups": {
    now: counts(5, { files: 16 }),
    backups: [
      backup("000006-20261222-180001-you", "2026-12-22T18:00:01Z", "you", { inside: counts(4, { others: true }) }),
      backup("000005-20261220-091500-restore", "2026-12-20T09:15:00Z", "restore", { inside: { ...none, screens: 1 } }),
      backup("000004-20261219-200000-file", "2025-03-01T07:30:00Z", "file", {
        bytes: 1_310_000_000,
        program: "2.0.0-beta.3",
        inside: counts(23, { files: 418, displays: 11 }),
        packages: [
          { id: "acme.lamps", title: "Lamps", here: false },
          { id: "acme.long", title: LONG, here: false },
        ],
        left: [`mine/${LONG}/notes.txt`, "mine/screens/desk/Thumbs.db"],
        more: 7,
      }),
      backup("000003-20261212-114200-update", "2026-12-12T11:42:00Z", "update", {
        inside: undefined,
        program: undefined,
        packages: [],
        problem: "Invalid or damaged backup. Choose another backup.",
      }),
      backup("000002-20261201-114200", "2026-12-01T11:42:00Z", "unknown", { inside: none }),
    ],
  },
};
const putBack = (at) => (p) =>
  p
    .getByRole("button", { name: /^Restore backup from/ })
    .nth(at)
    .click();
const status = (own) => ({ ...own, data: { ...own.data, folder: "C:\\Users\\you\\AppData\\Local\\Sidegrid" } });
const typed = (words) => (p) => p.getByRole("searchbox").fill(words);

export const states = [
  ...Object.entries({ touch: {}, "touch-none": { touchscreens: [] }, "touch-off": { off: true } }).map(
    ([name, more]) => ({
      ...group("touch", "Touch", { name, isInApp: true }),
      answers: {
        ...answers,
        "/api/files/settings": { ...settings, ...(more.off && { touch: { read: false } }) },
        "/api/files/displays": {
          format: 1,
          displays: [
            ...(name === "touch-none"
              ? []
              : [
                  {
                    id: "desk",
                    title: "Desk panel",
                    kind: "page",
                    panel: { port: "USBROOT(0)-4.2", usb: "222A:0001" },
                  },
                  { id: "hall", title: "Hall", kind: "page", panel: { port: "USBROOT(0)-9", usb: "1234:ABCD" } },
                ]),
            { id: "wall", title: "Wall", kind: "page" },
            { id: "long", title: LONG, kind: "page" },
          ],
        },
        "/api/touchscreens": {
          touchscreens: [
            { port: "USBROOT(0)-4.2", usb: "222A:0001", title: "Example Multi-Touch", ready: true, known: true },
            { port: "USBROOT(0)-5", usb: "222A:0002", title: LONG, driver: "HidUsb", ready: false, known: true },
            { port: "USBROOT(0)-6.1", usb: "1111:2222", ready: true },
            { port: "USBROOT(0)-7", usb: "222A:0003", title: "Example Pad", ready: false, part: true, known: true },
          ],
          displays: [{ id: "desk", state: "connected" }],
          ...more,
        },
      },
    }),
  ),
  group("start", "Start", { answers }),
  group("look", "Appearance", { answers }),
  group("units", "Units and time", { answers }),
  group("network", "Network", { answers }),
  group("network", "Network", {
    name: "others",
    answers,
    act: async (p) => {
      await p.getByRole("switch", { name: "Let other devices connect" }).click();
      await p.getByRole("textbox", { name: "Port" }).fill("4000");
      await p.keyboard.press("Enter");
      await button(p, "Cancel").scrollIntoViewIfNeeded();
    },
  }),
  group("network", "Network", {
    name: "certificate",
    answers: {
      ...answers,
      "/api/network": { ...network, others: true, secure: true },
      "/api/secure": {
        on: true,
        works: true,
        certificate: {
          fingerprint: "a1b2c3d4e5f60718".repeat(4),
          until: "2036-12-26T10:00:00Z",
          ends: false,
          names: ["living-room.local", "desk.lan"],
          networks: ["192.168.1.0/24"],
        },
        leftOut: ["10.0.0.5", "panel.example.org"],
        never: [
          { name: "co.uk", why: "shared" },
          { name: "desk", why: "word" },
        ],
      },
    },
    act: (p) => p.getByText("can't be in a certificate").scrollIntoViewIfNeeded(),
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
  group("safety", "Safety", {
    name: "programs",
    answers: { ...answers, ...programs },
    act: (p) => has("No assigned buttons")(p).waitFor(),
  }),
  group("safety", "Safety", {
    name: "programs-started",
    answers: { ...answers, ...programs },
    act: (p) => p.getByRole("region", { name: "Program launch history" }).waitFor(),
    open: (p) => p.getByRole("heading", { name: "Program launch history" }).evaluate((own) => own.scrollIntoView()),
  }),
  group("safety", "Safety", {
    name: "programs-remove",
    answers: { ...answers, ...programs },
    act: async (p) => {
      await has("No assigned buttons")(p).waitFor();
      await button(p, "Remove Editor").click();
    },
    open: (p) => button(p, "Keep").scrollIntoViewIfNeeded(),
  }),
  group("safety", "Safety", {
    name: "programs-change",
    answers: { ...answers, ...programs },
    act: async (p) => {
      await button(p, "Edit Editor").click();
      await p.getByLabel("Arguments").fill('--open\nD:\\Work & notes\\to do.txt\n\nsay "100%" ');
    },
  }),
  group("safety", "Safety", {
    name: "programs-yes",
    answers: { ...answers, ...programs },
    act: async (p) => {
      await p.route("**/api/starts/look", (route) => route.fulfill({ status: 204 }));
      await button(p, "Edit Editor").click();
      await p.getByLabel("Arguments").fill('--open\nD:\\Work & notes\\to do.txt\n\nsay "100%" ');
      await button(p, "Continue").click();
      await button(p, "Allow program").waitFor();
    },
  }),
  group("safety", "Safety", {
    name: "programs-refused",
    answers,
    act: async (p) => {
      await button(p, "Allow a program").click();
      await p.getByLabel("Program file").fill("C:\\Tools\\nightly.bat");
      await button(p, "Continue").click();
      await p.getByRole("dialog").getByRole("alert").waitFor();
    },
    open: (p) => p.getByRole("dialog").getByRole("alert").scrollIntoViewIfNeeded(),
  }),
  group("safety", "Safety", {
    name: "games",
    answers: withGames,
    open: (p) => isThere("Your own games")(p).evaluate((own) => own.scrollIntoView()),
  }),
  group("safety", "Safety", {
    name: "games-change",
    answers: withGames,
    act: (p) => button(p, "Edit Paper Moon").click(),
  }),
  group("trouble", "Troubleshoot", {
    answers: { ...answers, "/api/logs/server": { lines }, "/api/status": status },
  }),
  group("trouble", "Troubleshoot", {
    name: "report",
    answers,
    act: async (p) => {
      await button(p, "Create report").click();
      await has("System: ")(p).waitFor();
      await button(p, "Refresh report").scrollIntoViewIfNeeded();
    },
  }),
  group("trouble", "Troubleshoot", {
    name: "report-gone",
    answers: { ...answers, "/api/report": "gone" },
    act: async (p) => {
      await button(p, "Create report").click();
      await has("No additional details")(p).waitFor();
      await button(p, "Refresh report").scrollIntoViewIfNeeded();
    },
  }),
  group("backups", "Backups", { answers: { ...answers, ...backups }, act: (p) => has("Manual backup")(p).waitFor() }),
  group("backups", "Backups", {
    name: "backups-none",
    answers: { ...answers, "/api/backups": { backups: [], now: counts(1) } },
    act: (p) => has("No backups yet.")(p).waitFor(),
  }),
  group("backups", "Backups", {
    name: "backups-gone",
    answers: { ...answers, "/api/backups": "gone" },
    act: async (p) => {
      await button(p, "Back up now").click();
      await p.getByRole("alert").nth(1).waitFor();
    },
  }),
  group("backups", "Backups", {
    name: "backups-end",
    answers: { ...answers, ...backups },
    act: async (p) => {
      await p.route("**/api/backup-file", (route) =>
        route.fulfill({ status: 422, json: { error: { code: "unusable", say: "Choose a Sidegrid backup file." } } }),
      );
      await p.getByLabel("Backup file").setInputFiles({ name: "a.zip", mimeType: "", buffer: Buffer.from("a") });
      await p.getByRole("alert").scrollIntoViewIfNeeded();
    },
  }),
  group("backups", "Backups", {
    name: "backups-delete",
    answers: { ...answers, ...backups },
    act: (p) =>
      p
        .getByRole("button", { name: /^Delete backup from/ })
        .first()
        .click(),
  }),
  group("backups", "Backups", {
    name: "backups-put-back",
    answers: { ...answers, ...backups },
    act: putBack(0),
  }),
  group("backups", "Backups", {
    name: "backups-other-pc",
    answers: { ...answers, ...backups },
    act: async (p) => {
      await putBack(2)(p);
      await has("and 7 more")(p).scrollIntoViewIfNeeded();
    },
  }),
  group("backups", "Backups", {
    name: "backups-stuck",
    answers: { ...answers, ...backups },
    act: async (p) => {
      const say = "Can't write to file. Close other apps using it and retry.";
      await p.route("**/restore", (route) => route.fulfill({ status: 503, json: { error: { code: "busy", say } } }));
      await putBack(0)(p);
      await button(p, "Restore").click();
      await p.getByRole("dialog").getByRole("alert").waitFor();
    },
  }),
  group("trouble", "Troubleshoot", {
    name: "reset",
    answers: { ...answers, "/api/logs/server": { lines }, "/api/status": status },
    act: (p) => button(p, "Reset everything…").waitFor(),
    open: (p) => button(p, "Reset everything…").scrollIntoViewIfNeeded(),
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
      await button(p, "What's new").click();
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
      await p.getByRole("textbox", { name: "Sensor app address" }).fill("192.168.1.21");
      await p.keyboard.press("Enter");
      await has("Server not responding. Changes will save")(p).waitFor();
      await has("Retrying automatically.")(p).waitFor();
    },
  }),
  group("network", "Network", {
    name: "nowhere",
    answers,
    act: async (p) => {
      await p.route("**/api/**", (route) => route.abort());
      await p.getByRole("textbox", { name: "Sensor app address" }).fill("192.168.1.21");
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
        await button(p, "Cancel").waitFor();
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
  group("look", "Appearance", {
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
