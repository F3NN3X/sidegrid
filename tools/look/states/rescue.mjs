import { button } from "../made-up.mjs";

const usual = {
  tries: 1,
  port: 3932,
  program: null,
  free: null,
  address: null,
  mode: null,
  lost: null,
  folder: "C:\\Users\\you\\AppData\\Local\\Sidegrid",
};
const lines = [
  "2026-12-22T18:00:01Z 2 comes after 1: the backup 000003-20261222-180001 was made",
  ...Array.from(
    { length: 30 },
    (_, i) => `2026-12-22T18:01:${String(i + 10)}Z the plugins cannot start: no more memory`,
  ),
];
const lost = {
  why: "this is not valid JSON: key must be a string at line 1 column 3",
  now: "state/set-aside/20261222-180001/state/settings.json",
  good: { file: "state/last-good/settings.json", when: "2026-12-21T09:30:00Z" },
};
const taken = { kind: "port", say: "port 3932 is in use by example.exe.", program: "example.exe", free: 3933 };
const ends = { kind: "ends", say: "the plugins cannot start: no more memory." };
const more = (p) => p.locator("summary").click();
const page = (name, told, further = {}) => ({
  name,
  window: "rescue",
  app: { rescue_state: { ...usual, ...told }, rescue_log: lines, ...further.says },
  until: (p) => button(p, "Try again"),
  act: further.act,
});

export const states = [
  page("port", taken),
  page("port-more", taken, { act: more }),
  page("port-refused", taken, {
    says: { rescue_port: { no: { say: "Nothing was changed: port 3933 is in use by other.exe.", left: [] } } },
    act: async (p) => {
      await button(p, "Use this port").click();
      await p.getByRole("alert").waitFor();
    },
  }),
  page("port-preview", {
    ...taken,
    say: "Sidegrid Preview is open and has port 3932. Close it from its icon by the clock, and Sidegrid goes on by itself. What you had there was copied at the first start, so you can also uninstall it: leave its box for the application data empty.",
    program: "sidegrid-server.exe",
  }),
  page("port-windows", { kind: "port", say: "Windows doesn't give out port 3932: access denied.", free: 3940 }),
  page("lost", { ...taken, lost }),
  page("lost-for-good", { ...taken, lost: { ...lost, good: null } }),
  page("ends", ends),
  page("ends-same", ends, {
    act: async (p) => {
      await button(p, "Try again").click();
      await p.evaluate(() => dispatchEvent(new Event("sidegrid-rescue")));
      await p.getByText("is as it was").waitFor();
    },
  }),
  page("ends-newer", ends, {
    says: {
      update_state: {
        installed: true,
        version: "2.0.0-beta.1",
        beta: true,
        doing: "nothing",
        channel: "beta",
        wanted: false,
        found: { version: "2.0.0-beta.2", news: "- The server starts again.", ready: false, later: false },
      },
    },
  }),
  page("missing", { kind: "missing", say: "the file sidegrid-server.exe is missing." }),
  page("folder", {
    kind: "folder",
    say: "cannot use the folder D:\\Sidegrid: The system cannot find the path specified. (os error 3)",
    folder: "D:\\Sidegrid",
  }),
  page("window", { kind: "window", say: "the web engine that shows Sidegrid's windows stopped again and again." }),
  page("reset", ends, {
    act: async (p) => {
      await more(p);
      await button(p, "Reset everything…").click();
      await p.getByRole("dialog").waitFor();
    },
  }),
  page("reset-left", ends, {
    says: {
      rescue_reset: { no: { say: "", left: ["mine/notes.txt", "state/connections.json: connections[0].password"] } },
    },
    act: async (p) => {
      await more(p);
      await button(p, "Reset everything…").click();
      await button(p, "Reset everything").click();
      await button(p, "Reset all the same").waitFor();
    },
  }),
  page("reset-halfway", ends, {
    says: {
      rescue_reset: {
        no: {
          say: "A backup is being put back, or everything is being reset, and that goes on as soon as no other program holds its files.",
          left: [],
          halfway: true,
        },
      },
    },
    act: async (p) => {
      await more(p);
      await button(p, "Reset everything…").click();
      await button(p, "Reset everything").click();
      await button(p, "Close").last().waitFor();
    },
  }),
];
