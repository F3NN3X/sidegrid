import { createReadStream, existsSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { listen } from "./listen.mjs";

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const UNITS = { temperature: "C", wind: "m/s", clock: "24", showSeconds: true, date: "en-GB" };

/**
 * A server that has only what the test says, and says it when the test wants: for lists whose rows come and go, and for what comes 20 times
 * a second. The page is the built one. `known` is what each value is (WireValue), by its name, `more` what else the display is told
 * (WireOwnScreen), and `said` answers what the page sends: a status and a body, as soon as it likes. `serves` may answer a request itself,
 * and says whether it did. With `slow` a value comes so many milliseconds after the page asked for it by its name, and never by itself.
 */
export async function madeUpDisplay({
  screen,
  widgets,
  scripts = {},
  known,
  values,
  history = {},
  more = {},
  said,
  themes,
  serves,
  slow,
}) {
  const open = new Set();
  let isAway = false;
  const sent = [];
  const now = { ...values };
  const asked = [];
  const told = Object.entries(known).map(([id, one]) => ({ id, label: id, source: "made-up", type: "number", ...one }));
  const own = {
    version: "1",
    display: {},
    screen,
    widgets,
    scripts,
    themes: {},
    changes: {},
    gone: [],
    lacks: {},
    values: Object.keys(known),
    units: UNITS,
    ...more,
  };
  const answers = {
    "/api/screen": () => own,
    "/api/values": () => ({ values: told }),
    "/api/history": (query) => history[query.get("name")],
  };
  const say = (event, data) => {
    for (const answer of open) answer.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`);
  };
  let shown = screen.pages[0].id;
  const names = new Set();
  /** Says those that the page listens to, after a while. */
  const sayAsked = (asked) => {
    for (const name of asked) names.add(name);
    const set = () => Object.fromEntries(asked.filter((name) => name in now).map((name) => [name, now[name]]));
    setTimeout(() => say("values", { at: Date.now(), set: set() }), slow);
  };
  const live = (answer, asked) => {
    if (isAway) return answer.writeHead(503).end();
    answer.writeHead(200, { "content-type": "text/event-stream" });
    open.add(answer);
    answer.on("close", () => open.delete(answer));
    const at = Date.now();
    say("open", { connection: "one", version: 1, every: 10_000 });
    say("values", { at, full: true, set: slow === undefined ? now : {} });
    if (slow !== undefined) sayAsked(asked);
    say("screen", { version: own.version });
    say("page", { page: shown });
    say("island", { hidden: false });
  };
  const server = createServer((request, answer) => {
    const { pathname, searchParams } = new URL(request.url, "http://made.up");
    if (serves?.(request, answer)) return undefined;
    if (request.method === "POST" && !pathname.startsWith("/api/live/")) {
      let body = "";
      request.on("data", (part) => {
        body += part;
      });
      request.on("end", async () => {
        sent.push([pathname, JSON.parse(body)]);
        if (isAway) return request.socket.destroy();
        const [status, told = {}] = (await said?.(pathname, JSON.parse(body))) ?? [200];
        answer.writeHead(status, { "content-type": "application/json" });
        answer.end(JSON.stringify(told));
      });
      return;
    }
    if (slow !== undefined && pathname.startsWith("/api/live/")) {
      let body = "";
      request.on("data", (part) => {
        body += part;
      });
      request.on("end", () => sayAsked(JSON.parse(body).names.filter((name) => !names.has(name))));
    } else request.resume();
    if (pathname === "/api/live") return live(answer, (searchParams.get("names") ?? "").split(","));
    if (pathname.startsWith("/api/themes/") && themes) return themes(pathname.slice(12), answer);
    if (pathname.startsWith("/api/")) {
      asked.push(request.url);
      const said = request.method === "POST" ? {} : answers[pathname]?.(searchParams);
      answer.writeHead(said ? 200 : 404, { "content-type": "application/json" });
      return answer.end(JSON.stringify(said ?? {}));
    }
    const file = join("dist", pathname === "/" ? "screen/index.html" : pathname);
    if (!existsSync(file)) return answer.writeHead(404).end();
    answer.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
    return createReadStream(file).pipe(answer);
  });
  await listen(server);
  return {
    address: `http://127.0.0.1:${server.address().port}/#key`,
    /** What the page asked for, without the values that come by themselves. */
    asked,
    /** Says that these values are others now, in one message. */
    set(changed) {
      Object.assign(now, changed);
      say("values", { at: Date.now(), set: changed });
    },
    show(page) {
      shown = page;
      say("page", { page });
    },
    /** What the page sent, each with where to. */
    sent,
    /** Says anything else that is told to a display. */
    say,
    /** The server is gone, and is there again. */
    leave() {
      isAway = true;
      names.clear();
      for (const answer of open) answer.end();
    },
    back() {
      isAway = false;
    },
    /** Sends the display another screen, or the same one in other units. */
    put(changed) {
      Object.assign(own, changed, { version: String(Number(own.version) + 1) });
      say("screen", { version: own.version });
    },
    async remove() {
      for (const answer of open) answer.end();
      server.closeAllConnections();
      await new Promise((done) => server.close(done));
    },
  };
}
