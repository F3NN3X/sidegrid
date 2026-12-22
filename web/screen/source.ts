// What this display gives the engine: the live connection, and what else is asked of the server for a screen.
import type { Source, ThemeAsked } from "../engine/source.ts";
import type { Live } from "../engine/values/live.ts";
import type { WireError, WireHistory, WireTheme } from "../formats/types.ts";
import { ask, send } from "./server.ts";

/** Where a file is that a screen names, or the picture that a value has now: the server says that as the way to it. */
function address(name: string): string | undefined {
  if (/^\/api\/(plugin-)?picture\/[\w-]+$/.test(name)) return name;
  const [from, own] = [name.slice(0, name.indexOf("/")), parts(name.slice(name.indexOf("/") + 1))];
  if (from === "files") return `/api/screen/files/${own}`;
  return from === "mine" ? `/api/library/${own}` : undefined;
}

/** No picture is larger than this, and none takes longer: a browser has only a few connections to one server. */
const [LARGEST, LONGEST] = [20 * 1024 * 1024, 30_000];

/** All of an answer, as long as it is a picture or a font and there is an end to it. */
async function whole({ headers, body }: Response): Promise<Blob | undefined> {
  const type = headers.get("content-type") ?? "";
  if (!body || !/^(image\/|font\/woff2)/.test(type) || Number(headers.get("content-length") ?? 0) > LARGEST)
    return undefined;
  const reader = body.getReader();
  const all: Uint8Array<ArrayBuffer>[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return new Blob(all, { type });
    size += value.length;
    if (size > LARGEST) return undefined;
    all.push(value);
  }
}

/** How many files are asked for at a time. The others wait, so there is always a connection left for the page itself. */
const AT_ONCE = 3;
let asked = 0;
const waiting: (() => void)[] = [];

/** Runs it when it is its turn. One that isn't wanted any more leaves the line, and gives nothing. */
async function inTurn<T>(run: () => Promise<T>, stop?: AbortSignal): Promise<T | undefined> {
  if (asked >= AT_ONCE) {
    const isWanted = await new Promise<boolean>((done) => {
      const go = () => {
        stop?.removeEventListener("abort", leave);
        done(true);
      };
      const leave = () => {
        waiting.splice(waiting.indexOf(go), 1);
        done(false);
      };
      waiting.push(go);
      stop?.addEventListener("abort", leave, { once: true });
    });
    if (!isWanted) return undefined;
  } else asked++;
  try {
    return await run();
  } finally {
    // Its place goes to the next one.
    const next = waiting.shift();
    if (next) next();
    else asked--;
  }
}

async function file(name: string, stop?: AbortSignal): Promise<Blob | undefined> {
  const path = address(name);
  if (path === undefined || stop?.aborted) return undefined;
  // All text waits for a font, and those are on the PC itself.
  return path.endsWith(".woff2") ? loaded(path, stop) : inTurn(() => loaded(path, stop), stop);
}

async function loaded(path: string, stop?: AbortSignal): Promise<Blob | undefined> {
  // What isn't wanted, or is taking too long, is let go of with its connection.
  const mine = new AbortController();
  const end = () => mine.abort();
  if (stop?.aborted) return undefined;
  stop?.addEventListener("abort", end);
  const timer = setTimeout(end, LONGEST);
  try {
    const answer = await ask(path, { signal: mine.signal });
    return answer.ok ? await whole(answer) : undefined;
  } catch {
    // Without an answer the place stays empty. What is live comes by itself when the server is back.
    return undefined;
  } finally {
    clearTimeout(timer);
    stop?.removeEventListener("abort", end);
    end();
  }
}

/** Asks for something of a theme. It fails when the server is busy or not well, and will be again. With 422 it says why there is none. */
async function ofTheme(path: string): Promise<Response | undefined> {
  const answer = await ask(`/api/themes/${path}`);
  if (answer.status >= 500 || answer.status === 429) throw new Error(`the server says ${answer.status}`);
  return answer.ok || answer.status === 422 ? answer : undefined;
}
/** A name as a path. Dots alone would lead out of it. */
const parts = (name: string) =>
  name
    .split("/")
    .map((part) => (/^\.*$/.test(part) ? "-" : encodeURIComponent(part)))
    .join("/");
/** What was chosen for a theme. Its version is there too, so nothing on the way gives an older one. */
function chosen({ version, palette, options }: ThemeAsked): string {
  const query = new URLSearchParams();
  if (version) query.set("v", version);
  if (palette) query.set("palette", palette);
  if (options) query.set("options", JSON.stringify(options));
  return query.toString();
}

/** Sends it, and says whether it was done. */
const done = async (path: string, body: unknown, options?: RequestInit) =>
  (await send(path, body, options).catch(() => undefined))?.ok ?? false;
/** Milliseconds somebody waits for an alert to go. */
const SOON = 2000;

export function sourceOf(live: Live, wonder: Source["wonder"]): Source {
  return {
    values: live,
    clock: {
      now: Date.now,
      every(ms, tick) {
        const timer = setInterval(tick, ms);
        return () => clearInterval(timer);
      },
    },
    async history(name, minutes) {
      const answer = await ask(`/api/history?${new URLSearchParams({ name, span: String(minutes) })}`);
      // The server is busy or not well, and will be again.
      if (answer.status >= 500 || answer.status === 429) throw new Error(`the server says ${answer.status}`);
      return answer.ok ? ((await answer.json()) as WireHistory) : undefined;
    },
    wonder,
    file,
    async theme(asked) {
      const answer = await ofTheme(`${parts(asked.use)}?${chosen(asked)}`);
      if (answer?.status === 422) return { why: ((await answer.json()) as WireError).error.say };
      return (await answer?.json()) as WireTheme | undefined;
    },
    themeFile: async ({ use, version }, file) =>
      (await ofTheme(`${parts(use)}/${parts(file)}?${chosen({ use, version })}`))?.blob(),
    run: (command) => done("/api/do", command),
    touch: (touch) => done("/api/touch", touch),
    seen: (id) => done("/api/seen", { id }, { signal: AbortSignal.timeout(SOON) }),
  };
}
