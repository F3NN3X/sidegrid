import { button, LONG, otherPcs, range, stream, text, withOtherPcs } from "../made-up.mjs";

const OFF = { fields: {}, secrets: [], version: "1" };
const connections = [
  { ...OFF, id: "obs-studio", title: "OBS Studio", for: "obs", state: "ok", address: "http://127.0.0.1:4455" },
  { ...OFF, id: "work", title: "Work", for: "calendar", state: "key", say: "Enter the link again." },
  { ...OFF, id: "youtube", title: "YouTube", for: "youtube", state: "wrong", say: "YouTube doesn't answer." },
  { ...OFF, id: "steam", title: "Steam", for: "steam", state: "off" },
];

const deck = { ...OFF, id: "deck", title: "Stream Deck", for: "deck", state: "ok" };
const keys = (count) =>
  range(count).map((i) => ({ id: String(i), title: i % 3 ? null : `Scene ${i + 1}`, picture: null }));
/** What the live connection says at once, and then it ends. */
const values = {
  "deck.decks": [
    { id: "one", name: "Sidegrid 1", columns: 5, rows: 3, state: "ready" },
    { id: "two", name: LONG.slice(0, 40), columns: 8, rows: 2, state: "away" },
  ],
  "deck.one.keys": keys(15),
  "deck.two.keys": keys(16),
};
const live = stream(["values", { at: 0, full: true, set: values }]);

/** How the sources are doing, said once. */
const doing = (sources, set = {}) =>
  stream(["sources", { full: true, sources }], ["values", { at: 0, full: true, set }]);
const main = { address: "http://127.0.0.1:5000", title: "Rust Panel 1.2", main: true, answers: true };
const other = { address: "http://infopanel-2.localhost", title: "InfoPanel 2.0.0", main: false, answers: true };
const uses = [
  { kind: "screens", id: "mine/desk", title: "Desk", pages: ["Work", "Games"], rules: true },
  { kind: "screens", id: "mine/long", title: LONG, everywhere: true },
  { kind: "alerts", id: "hot", title: "The processor is hot" },
];
/** A PC with two of what most have one of. */
const parts = doing(
  { "sensor-api": { state: "ok" }, clock: { state: "ok" } },
  {
    cpus: [{ id: "cpu", name: "Ryzen 9 9950X" }],
    gpus: [
      { id: "a", name: "GeForce RTX 5090" },
      { id: "b", name: "Radeon Graphics" },
    ],
    "net.adapters": [
      { id: "wire", name: "Ethernet" },
      { id: "air", name: "Wi-Fi 7" },
    ],
    "pc.sensors": [
      { id: "psu", name: "Power supply", kind: "power", power: 312 },
      { id: "package", name: "CPU Package", kind: "power", part: "cpu", power: 88 },
    ],
  },
);
/** What was kept of the last minute. */
const minute = {
  to: Date.now(),
  points: range(60).map((i) => {
    const value = Math.round(40 + 12 * Math.sin(i / 7) + (i % 4));
    return [Date.now() - (60 - i) * 1000, value, value, value];
  }),
};
const card = (p, name) => p.getByRole("listitem", { name });
const calendars = ["Home", "Club"].map((title) => ({
  ...OFF,
  ...{ id: title.toLowerCase(), title, for: "calendar", state: "ok" },
}));
const places = ["Bergen", "Oslo", "Tromsø"].map((title) => ({
  ...{ ...OFF, id: title.toLowerCase(), title, for: "weather", state: "ok" },
}));
const eleven = [
  ...[...connections.slice(0, 3), ...calendars, ...places],
  { ...OFF, id: "twitch", title: "Twitch", for: "twitch", state: "ok" },
  { ...OFF, id: "router", title: "Router", for: "ping", state: "ok" },
  { ...OFF, id: "deck", title: "Stream Deck", for: "deck", state: "ok" },
];
/** The sources with a name of the user's own, and hidden. */
const called = (all) => ({
  ...all,
  sources: all.sources.map((one) =>
    one.id === "pc" ? { ...one, given: one.title, title: "The tower", hidden: true } : one,
  ),
});
/** Names that are cut off, and a source that has no values now. */
const longer = (all) => ({
  ...all,
  sources: [
    ...all.sources.map((one) => (one.id === "pc" ? { ...one, title: LONG } : one)),
    { id: "work", title: "Work calendar", reader: "calendar" },
  ],
});
/** A device that speaks SNMP, with the fields that the app brings itself. */
const either = (...all) => all.map((value) => ({ value, title: value }));
const nas = {
  ...{ for: "made.up/snmp", title: "NAS over SNMP", address: "yours", example: "192.168.1.20" },
  setup: ["Open the control panel of your NAS and turn on SNMP.", "Add a user with SHA and AES."],
  fields: [
    {
      ...{ type: "choice", id: "version", title: "Version", default: "3" },
      options: [
        { value: "3", title: "SNMP v3" },
        { value: "2c", title: "SNMP v2c (not encrypted)" },
      ],
    },
    { type: "text", id: "user", title: "User" },
    ...[
      { type: "choice", id: "sign", title: "Sign-in method", default: "SHA-256", options: either("SHA-256", "SHA-1") },
    ],
    { type: "secret", id: "password", title: "Password" },
    {
      ...{ type: "choice", id: "seal", title: "Encryption", default: "AES-128", options: either("AES-128", "none") },
      hint: "With None, anyone on your network can read what the device answers.",
    },
    { type: "secret", id: "seal-password", title: "Encryption password" },
    {
      type: "secret",
      id: "community",
      title: "Community",
      hint: "Sent unencrypted, so anyone on your network can read it.",
    },
  ],
  onlyWith: [
    ...["user", "sign", "password", "seal", "seal-password"].map((field) => ({ field, with: "version", is: ["3"] })),
    { field: "seal-password", with: "seal", is: ["AES-128"] },
    { field: "community", with: "version", is: ["2c"] },
  ],
};
const device = {
  ...{ ...OFF, id: "nas", title: "Attic NAS", for: nas.for, state: "ok", address: "snmp://192.0.2.20:161" },
  ...{ fields: { version: "3", user: "reader", seal: "AES-128" }, secrets: ["password", "seal-password"] },
};
const withDevice = {
  "/api/connections": { connections: [device] },
  "/api/connection-kinds": ({ kinds }) => ({ kinds: [...kinds, nas] }),
};
const openDevice = async (p) => {
  await button(card(p, "Attic NAS"), "Attic NAS").click();
  await p.getByLabel("Encryption password").waitFor();
  // Back at v3 it asks for all that the encryption it shows needs.
  await p.getByLabel("Encryption", { exact: true }).selectOption("none");
  await p.getByLabel("Version").selectOption("2c");
  await p.getByLabel("Version").selectOption("3");
  await p.getByLabel("Encryption password").waitFor();
};
const unsure = [{ kind: "screens", id: "mine/hall", title: "Hall" }];
/** As the settings have it. It is only shown: nothing here asks it. */
const RUST_PANEL = "http://127.0.0.1:39210";
const FAR = "http://192.0.2.20:39210";
const NO_DRIVER = "Enable “Read all sensors” in InfoPanel 2 for CPU temperature, speed, power and motherboard fans.";
const says = (words) => (p) => p.getByText(words);
const alone = (p) => p.getByRole("region", { name: "Local PC sensors" });
const isThere = text("Clear history");

const HOOK = "C:/Users/you/AppData/Local/Programs/Sidegrid/sidegrid-hook.exe";
const OLD_HOOK = "C:/Users/you/AppData/Local/Programs/Old/sidegrid-agent.exe";
const EVENTS = ["SessionStart", "UserPromptSubmit", "PreToolUse", "PermissionRequest", "Stop", "SessionEnd"];
const OWN = 'node "C:/Users/you/my-line.mjs" --colour';
/** A file of an agent that InfoPanel Studio has its lines in, with what taking over does. */
const agentFile = (agent, title, file, more) => {
  const hook = (does) => `{"type": "command", "command": ${JSON.stringify(does)}, "timeout": 5}`;
  const comes = EVENTS.map((name) => ({
    name: `hooks.${name}`,
    text: `{"hooks": [${hook(`${HOOK} hook ${agent} --at=QzovVXNlcnMveW91L21hZGUtdXA`)}]}`,
  }));
  const goes = EVENTS.map((name) => ({
    name: `hooks.${name}`,
    text: `{\n      "hooks": [\n        ${hook(`"${OLD_HOOK}" hook ${agent} --url=http://127.0.0.1:3922`)}\n      ]\n    }`,
  }));
  if (agent === "claude") {
    const line = (program) => ({
      name: "statusLine.command",
      text: JSON.stringify(`"${program}" statusline --wrap=bXk`),
    });
    comes.push(line(HOOK));
    goes.push(line(OLD_HOOK));
  }
  const own = agent === "claude" ? { own: OWN } : {};
  const old = { goes, comes, gone: false, ...own };
  return { agent, title, file: `C:\\Users\\you\\${file}`, state: "without", lines: comes, old, ...more };
};
const claudeFile = (more) => agentFile("claude", "Claude Code", ".claude\\settings.json", more);
const codexFile = (more) => agentFile("codex", "Codex", ".codex\\hooks.json", more);
const COPIES = "C:\\Users\\you\\AppData\\Local\\made-up\\agents-before";
const agents = (on, files) => ({
  "/api/agents": {
    on,
    codex: { on: false, file: "C:\\Users\\pebble\\AppData\\Local\\Programs\\OpenAI\\Codex\\bin\\codex.exe" },
    seen: "made-up",
    files,
    answers: [],
    copies: COPIES,
  },
});
const gone = (file) => ({ ...file, old: { ...file.old, gone: true } });
const copy = (agent, gone) => ({ file: `${COPIES}\\from-1x-${agent}-20261223-101500-01.json`, gone });

export const states = [
  {
    name: "fresh",
    answers: {
      "/api/live": {
        events: doing({
          "sensor-api": {
            state: "stopped",
            code: "not-found",
            say: "Rust Panel doesn't answer on this PC. Start it, and turn on its Data API.",
          },
          clock: { state: "ok" },
        }),
      },
      "/api/sensor-programs": { programs: [] },
      "/api/files/settings": { format: 1 },
    },
    until: text("Start Rust Panel on this PC."),
  },
  {
    name: "live",
    answers: { "/api/connections": { connections }, "/api/sensor-programs": { programs: [main, other] } },
    until: says("Rust Panel 1.2 gives"),
  },
  {
    // Values of the program that isn't the main one are used, by its own name.
    name: "beside",
    answers: {
      "/api/connections": { connections: [{ ...OFF, id: "ip", title: "InfoPanel 2", for: "infopanel", state: "ok" }] },
      "/api/sensor-programs": { programs: [main, other], used: { "rust-panel": 0, infopanel: 3 } },
    },
    until: says("Also read: 3 values from it are in use."),
  },
  {
    // Two other PCs beside this one, of which one is off.
    name: "pcs",
    answers: { "/api/connections": { connections: otherPcs }, "/api/values": withOtherPcs },
    until: text("Gaming PC"),
    act: (p) => button(card(p, "Gaming PC"), "Gaming PC").click(),
  },
  {
    name: "pc-new",
    until: text("Not connected yet"),
    act: async (p) => {
      await button(card(p, "Sensors of another PC"), "Sensors of another PC").click();
      await p.getByRole("form").getByLabel("Code").waitFor();
    },
  },
  {
    name: "pc-values",
    at: "sources/values/sensors-pc.gaming-pc",
    answers: { "/api/connections": { connections: otherPcs }, "/api/values": withOtherPcs },
    until: (p) => p.getByRole("table"),
  },
  {
    name: "sensors",
    answers: {
      "/api/sensor-programs": { programs: [main] },
      "/api/sensor-try": { ok: true, say: "Rust Panel 1.2 answers, with 312 readings." },
      "/api/rust-panel": { paired: false },
    },
    until: says("Rust Panel 1.2 gives"),
    act: async (p) => {
      await button(alone(p), "Change Rust Panel address").click();
      await button(p.getByRole("form"), "Test").click();
      await text("Rust Panel 1.2 answers, with 312 readings.")(p).waitFor();
    },
  },
  {
    // Rust Panel on another PC lets this one in no more.
    name: "code",
    answers: {
      "/api/live": {
        events: doing({
          "sensor-api": {
            state: "stopped",
            code: "pair",
            say: "Access revoked. Get a new code in Rust Panel.",
          },
        }),
      },
      "/api/sensor-programs": { programs: [{ address: FAR, main: true, answers: false }] },
      "/api/files/settings": { format: 1, network: { data: { address: FAR } } },
      "/api/rust-panel": { address: FAR, paired: true },
    },
    until: text("Enter a code"),
    act: async (p) => {
      await button(p, "Enter a code for Rust Panel").click();
      await p.getByRole("form", { name: "Rust Panel" }).getByLabel("Code").waitFor();
    },
  },
  {
    name: "connect",
    answers: { "/api/sensor-programs": { programs: [main] }, "/api/files/settings": { format: 1 } },
    until: says("Rust Panel 1.2 gives"),
    act: async (p) => {
      await p.getByRole("radio", { name: "InfoPanel 2" }).click();
      await p.getByRole("form", { name: "InfoPanel 2" }).waitFor();
    },
  },
  {
    name: "limited",
    answers: {
      "/api/live": { events: doing({ "sensor-api": { state: "ok", note: NO_DRIVER } }) },
      "/api/connections": { connections: [{ ...OFF, id: "ip", title: "InfoPanel 2", for: "infopanel", state: "ok" }] },
      "/api/sensor-programs": {
        programs: [
          { ...other, main: true },
          { ...main, main: false },
        ],
      },
      "/api/files/settings": { format: 1, network: { data: { address: other.address } } },
    },
    until: says("InfoPanel 2.0.0 gives"),
  },
  {
    // What was chosen doesn't answer, and the other one does.
    name: "instead",
    answers: {
      "/api/live": {
        events: doing({ "sensor-api": { state: "stopped", code: "not-found", say: "Nothing answers on this PC." } }),
      },
      "/api/connections": { connections: [{ ...OFF, id: "ip", title: "InfoPanel 2", for: "infopanel", state: "ok" }] },
      "/api/sensor-programs": { programs: [{ address: RUST_PANEL, main: true, answers: false }, other] },
      "/api/files/settings": { format: 1, network: { data: { address: RUST_PANEL } } },
    },
    until: text("Use InfoPanel 2"),
  },
  {
    name: "auto",
    answers: {
      "/api/live": { events: parts },
      "/api/sensor-programs": { programs: [main] },
      "/api/files/settings": { format: 1, pc: { gpu: "Radeon Graphics", adapter: "Old card" } },
    },
    until: text("Automatic device selection"),
    act: async (p) => {
      await text("Automatic device selection")(p).click();
      await p.getByLabel("Graphics card").waitFor();
    },
  },
  {
    name: "energy",
    answers: {
      "/api/live": { events: parts },
      "/api/sensor-programs": { programs: [main] },
      "/api/files/settings": { format: 1, energy: { price: 0.32, currency: "€", sensor: "psu" } },
    },
    until: text("Energy price"),
    act: async (p) => {
      await text("Energy price")(p).click();
      await p.getByLabel("Price per kWh").waitFor();
    },
  },
  {
    name: "near",
    answers: {
      "/api/connections": { connections: [...connections.slice(0, 1), ...calendars] },
      "/api/files/settings": { format: 1, calendar: { near: 30 } },
    },
    until: text("Club"),
    act: async (p) => {
      await button(p, "Club").click();
      await p.getByLabel("Upcoming appointment window (minutes)", { exact: true }).waitFor();
    },
  },
  {
    name: "device",
    answers: withDevice,
    until: text("Attic NAS"),
    act: openDevice,
  },
  {
    // Another version asks for something else, and the rest is gone.
    name: "device-open",
    answers: withDevice,
    until: text("Attic NAS"),
    act: async (p) => {
      await openDevice(p);
      await p.getByLabel("Encryption", { exact: true }).selectOption("none");
      await p.getByLabel("Encryption password").waitFor({ state: "detached" });
      await p.getByLabel("Version").selectOption("2c");
      await p.getByLabel("Community").waitFor();
      await p.getByLabel("User", { exact: true }).waitFor({ state: "detached" });
    },
  },
  {
    name: "called",
    at: "sources/values/pc/about",
    answers: {
      "/api/values": called,
      "/api/files/settings": { format: 1, sources: { names: { pc: "The tower" }, hidden: ["pc"] } },
    },
    until: text("Show in value picker"),
  },
  {
    // As calm with this many as with a few.
    name: "eleven",
    answers: {
      "/api/live": { events: doing({ "sensor-api": { state: "ok" }, clock: { state: "ok" } }) },
      "/api/connections": { connections: eleven },
      "/api/connection-kinds": ({ kinds }) => ({
        kinds: [...kinds, ...range(11).map((i) => ({ for: `made.up/${i}`, title: `Server ${i + 1}`, fields: [] }))],
      }),
      "/api/sensor-programs": { programs: [main] },
    },
    until: text("Bergen"),
  },
  {
    // Nothing has to be done about any of these.
    name: "quiet",
    answers: {
      "/api/live": {
        events: doing(
          { "sensor-api": { state: "ok" }, clock: { state: "ok" }, wavelink: { state: "ok" }, audio: { state: "ok" } },
          { "wavelink.connected": false },
        ),
      },
      "/api/values": (all) => ({
        ...all,
        sources: all.sources.map((one) => (["wavelink", "audio"].includes(one.id) ? { ...one, reader: one.id } : one)),
      }),
      "/api/connections": {
        connections: [
          connections[1],
          {
            ...connections[0],
            state: "wrong",
            away: true,
            say: "Start OBS and enable its WebSocket server.",
          },
          connections[3],
        ],
      },
      "/api/sensor-programs": { programs: [main] },
    },
    until: text("No data"),
  },
  {
    name: "source",
    until: text("Clock"),
    act: async (p) => {
      await button(p, "Clock").click();
      await text("Show in value picker")(p).waitFor();
    },
  },
  {
    name: "needs",
    answers: { "/api/connections": { connections } },
    until: text("Work"),
    act: (p) => p.getByLabel("State").selectOption("needs"),
  },
  { name: "empty", until: text("Not connected yet") },
  {
    name: "usual",
    answers: { "/api/connections": { connections } },
    until: text("Work"),
    act: async (p) => {
      await button(card(p, "OBS Studio"), "OBS Studio").click();
      await p.getByRole("form").waitFor();
    },
  },
  {
    name: "remove",
    answers: { "/api/connections": { connections }, "/api/connections/steam/uses": { uses, unsure } },
    until: text("Work"),
    act: async (p) => {
      await button(card(p, "Steam"), "Steam").click();
      await button(p.getByRole("form"), "Remove").click();
    },
  },
  {
    name: "much",
    answers: {
      "/api/connections": {
        connections: range(40).map((i) => ({
          ...connections[i % 4],
          id: `c${i}`,
          title: i % 6 ? `Connection ${i}` : `${LONG} ${i}`,
        })),
      },
    },
    until: text("Connection 1"),
  },
  {
    name: "sign-in",
    until: text("Not connected yet"),
    act: async (p) => {
      await button(card(p, "YouTube"), "YouTube").click();
      await button(p.getByRole("form"), "Sign in").click();
      await p.getByRole("form").getByRole("alert").waitFor();
    },
  },
  {
    name: "discord",
    until: text("Not connected yet"),
    act: async (p) => {
      await button(card(p, "Discord"), "Discord").click();
      await p.getByRole("form").getByRole("button", { name: "Copy the address" }).waitFor();
    },
  },
  {
    name: "spotify",
    until: text("Not connected yet"),
    act: async (p) => {
      await button(card(p, "Spotify"), "Spotify").click();
      await p.getByRole("form").getByRole("button", { name: "Copy the address" }).waitFor();
    },
  },
  {
    // What ends the line to Discord says so while Sidegrid holds a mute.
    name: "discord-muted",
    answers: {
      "/api/connections": {
        connections: [
          {
            ...OFF,
            id: "dc",
            title: "Discord",
            for: "discord",
            state: "ok",
            fields: { client: "4242" },
            secrets: ["access"],
          },
        ],
      },
      "/api/before-quit": { say: "x" },
    },
    until: text("Discord"),
    act: async (p) => {
      await button(card(p, "Discord"), "Discord").click();
      await p.getByText("Sidegrid muted you").scrollIntoViewIfNeeded();
    },
  },
  {
    name: "agents",
    at: "sources/agents",
    until: text("Preview changes"),
    act: async (p) => {
      await button(p, "Preview changes").click();
      await p.getByRole("article").first().waitFor();
    },
  },
  {
    name: "agents-from-1x",
    at: "sources/agents",
    answers: agents(false, [claudeFile(), codexFile()]),
    until: text("InfoPanel Studio receives agent activity"),
    act: (p) => p.getByText("Keep InfoPanel Studio entries").click(),
  },
  {
    name: "agents-1x-gone",
    at: "sources/agents",
    answers: agents(false, [
      gone(
        claudeFile({
          say: "A line in it looks like one of InfoPanel Studio's, but isn't as InfoPanel Studio wrote it, so it stays as it is. If you don't know it, look at the file in an editor.",
        }),
      ),
      codexFile({
        state: "closed",
        lines: [],
        old: undefined,
        say: "C:\\Users\\you\\.codex\\hooks.json is in two places on this PC at once (a hard link). Changing it here would part them, so it stays as it is. To undo the link, copy the file, delete this one, and give the copy its name. Or take the lines of Sidegrid out in an editor: those with sidegrid-hook.exe in them.",
      }),
    ]),
    until: text("InfoPanel Studio was removed but its entries remain"),
  },
  {
    name: "agents-beside-1x",
    at: "sources/agents",
    answers: agents(true, [claudeFile({ state: "other" }), codexFile({ state: "with" })]),
    until: text("InfoPanel Studio receives agent activity"),
  },
  {
    name: "agents-taken-over",
    at: "sources/agents",
    answers: agents(true, [
      claudeFile({
        state: "with",
        old: undefined,
        copy: copy("claude", false),
        say: "There was no line below Claude Code's prompt before ours, so statusLine goes when our lines are taken out, and this with it: padding: 3.",
      }),
      codexFile({ state: "with", old: undefined, copy: copy("codex", true) }),
    ]),
    until: text("Going back to InfoPanel Studio"),
    act: async (p) => {
      await p.getByText("Going back to InfoPanel Studio").click();
      await p.getByText("Original file").click();
    },
  },
  {
    name: "values",
    at: "sources/values/pc",
    answers: { "/api/history": minute },
    until: (p) => p.getByRole("table"),
    // Until the lines are drawn.
    act: (p) => p.waitForFunction(() => document.querySelectorAll('[data-trace] [d*="V"]').length > 3),
  },
  {
    name: "devices",
    at: "sources/values",
    until: (p) => p.getByRole("searchbox"),
    act: async (p) => {
      await p.getByRole("searchbox").fill("acme");
      await p.getByRole("button", { name: /^Acme Core 8/, expanded: true }).waitFor();
    },
  },
  {
    name: "folded",
    at: "sources/values",
    until: (p) => p.getByRole("table"),
    act: async (p) => {
      await button(p, "Collapse all").click();
      await p
        .getByRole("row", { name: /^Clock/ })
        .getByRole("button")
        .click();
      await p.getByRole("button", { name: /^Clock/, expanded: true }).waitFor();
    },
  },
  {
    name: "value",
    at: "sources/values",
    answers: {
      "/api/value-uses": { uses, unsure },
      "/api/values": (all) => ({
        ...all,
        values: all.values.map((one) =>
          one.id === "cpu.temp" ? { ...one, given: one.label, label: "How warm it is" } : one,
        ),
      }),
    },
    until: (p) => p.getByRole("searchbox"),
    act: async (p) => {
      await p.getByRole("searchbox").fill("warm");
      await button(p, "How warm it is").click();
      await isThere(p).click();
    },
  },
  {
    name: "list",
    at: "sources/values/pc",
    until: (p) => p.getByRole("searchbox"),
    act: async (p) => {
      await p.getByRole("searchbox").fill("drives");
      await p.getByRole("table").getByRole("button").first().click();
    },
  },
  ...["", "a", "nothing"].map((typed) => ({
    name: typed ? `chooser-${typed}` : "chooser",
    at: "sources/values/pc",
    until: (p) => p.getByRole("table"),
    act: async (p) => {
      await p.getByRole("button", { name: /^Source: / }).click();
      await p.getByRole("combobox").fill(typed);
    },
  })),
  {
    name: "chooser-long",
    at: "sources/values/pc",
    answers: { "/api/values": longer },
    until: (p) => p.getByRole("table"),
    act: async (p) => {
      await p.getByRole("button", { name: /^Source: / }).click();
      await p.getByRole("option", { name: LONG }).first().hover();
    },
  },
  {
    name: "values-none",
    at: "sources/values/work",
    answers: { "/api/values": longer },
    until: text("No matches"),
  },
  {
    name: "clear",
    at: "sources/values",
    until: (p) => p.getByRole("table"),
    act: async (p) => {
      await button(p, "Clear all history").click();
      await p.getByRole("dialog").waitFor();
    },
  },
  {
    name: "no-values",
    at: "sources/values",
    answers: { "/api/values": { sources: [], values: [] } },
    until: text("No values yet"),
  },
  {
    name: "decks",
    at: "sources/decks",
    answers: { "/api/connections": { connections: [deck] }, "/api/live": { events: live } },
    until: (p) => p.getByRole("form", { name: "Sidegrid 1" }),
    act: async (p) => {
      await button(p, "Stream Deck").click();
      await p.getByRole("form", { name: "Stream Deck" }).waitFor();
      await button(p.getByRole("form", { name: "Sidegrid 1" }), "Delete deck").click();
    },
  },
  {
    name: "leave",
    until: text("Not connected yet"),
    act: async (p) => {
      await button(p, "OBS Studio").click();
      await p.getByRole("textbox", { name: "Address" }).fill("http://127.0.0.1:4456");
      await button(p, "Steam").click();
      await p.getByRole("dialog").waitFor();
    },
  },
];
