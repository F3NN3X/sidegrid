// What a display gives the engine: the live connection, and what else is asked of the server for a screen.
import type { Playable, Search, Sites, Source, ThemeAsked, Went } from "../engine/source.ts";
import type { Live } from "../engine/values/live.ts";
import type { WireError, WireFont, WireFound, WireHistory, WireStreamAddress, WireTheme } from "../formats/types.ts";
import { appHere } from "./app.ts";
import { frameOf } from "./frame.ts";
import { ask, send } from "./server.ts";

/** How the server is asked, with whatever says who asks. */
type Ask = typeof ask;
type Asked = "history" | "file" | "video" | "stream" | "theme" | "themeFile" | "font";

/** Where a file is that a screen names, or the picture that a value has now: the server says that as the way to it. */
function address(name: string, beside: string): string | undefined {
  if (/^\/api\/(plugin-)?picture\/[\w-]+(\?wide=\d+)?$/.test(name)) return name;
  // One from the internet is fetched by the server, which knows from the screen that it is on it.
  if (name.startsWith("https://")) return `/api/outside-picture?${new URLSearchParams({ address: name })}`;
  const [from, own] = [name.slice(0, name.indexOf("/")), parts(name.slice(name.indexOf("/") + 1))];
  if (from === "files") return `${beside}/${own}`;
  return from === "mine" ? `/api/library/${own}` : undefined;
}

/** No picture is larger than this, and none takes longer: a browser has only a few connections to one server. */
const [LARGEST, LONGEST] = [20 * 1024 * 1024, 30_000];

/** The largest video the library takes, and how long none of it can come before it is given up. */
const [LARGEST_VIDEO, SILENT] = [70 * 1024 * 1024, 30_000];

const DRAWN = /^image\//;
/** All of an answer, as long as it is of this kind and there is an end to it. `came` hears of each part. */
async function whole(
  { headers, body }: Response,
  kind = DRAWN,
  largest = LARGEST,
  came = () => {},
): Promise<Blob | undefined> {
  const type = headers.get("content-type") ?? "";
  if (!body || !kind.test(type) || Number(headers.get("content-length") ?? 0) > largest) return undefined;
  const reader = body.getReader();
  const all: Uint8Array<ArrayBuffer>[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return new Blob(all, { type });
    came();
    size += value.length;
    if (size > largest) return undefined;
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

/** Each that plays keeps one of the few connections a browser has to one server, and the page needs some for itself. */
const MOST_STREAMS = 4;
let streams = 0;
/** One of those places is for something else. Returns how to give it back. */
export function takeStream() {
  streams++;
  return () => void streams--;
}

/** Where a clip or a stream is, for an element that can't send the key. */
async function stream(ask: Ask, name: string, stop: AbortSignal): Promise<Playable | undefined> {
  const [, picture] = /^\/api\/plugin-picture\/([0-9a-f]+)$/.exec(name) ?? [];
  if (!picture || stop.aborted || streams >= MOST_STREAMS) return undefined;
  streams++;
  stop.addEventListener("abort", () => streams--, { once: true });
  const headers = { "content-type": "application/json" };
  const answer = await ask("/api/stream", { method: "POST", headers, body: JSON.stringify({ picture }), signal: stop });
  return answer.ok ? { address: ((await answer.json()) as WireStreamAddress).address } : undefined;
}

/** A picture at a path of the server, when it is its turn. */
export async function file(ask: Ask, path: string | undefined, stop?: AbortSignal): Promise<Blob | undefined> {
  if (path === undefined || stop?.aborted) return undefined;
  return inTurn(() => loaded(ask, path, stop), stop);
}

async function loaded(ask: Ask, path: string, stop?: AbortSignal): Promise<Blob | undefined> {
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

/** A video isn't in the line with the pictures: it can take minutes, and there is one at a time. */
async function video(ask: Ask, path: string | undefined, stop: AbortSignal): Promise<Blob | undefined> {
  if (path === undefined || stop.aborted) return undefined;
  const mine = new AbortController();
  const end = () => mine.abort();
  let timer = setTimeout(end, SILENT);
  const came = () => {
    clearTimeout(timer);
    timer = setTimeout(end, SILENT);
  };
  stop.addEventListener("abort", end);
  try {
    const answer = await ask(path, { signal: mine.signal });
    return answer.ok ? await whole(answer, /^video\//, LARGEST_VIDEO, came) : undefined;
  } catch {
    return undefined;
  } finally {
    clearTimeout(timer);
    stop.removeEventListener("abort", end);
    end();
  }
}

/** Asks for something that is worn. It fails when the server is busy or not well, and will be again. With 422 it says why there is none. */
async function worn(ask: Ask, path: string, options?: RequestInit): Promise<Response | undefined> {
  const answer = await ask(`/api/${path}`, options);
  if (answer.status >= 500 || answer.status === 429) throw new Error(`server returned HTTP ${answer.status}`);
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

/**
 * What a screen is drawn with, however the server is asked: by a display with its key, or by the studio. `beside` is where the files are
 * that lie beside the screen.
 */
export function drawnWith(ask: Ask, beside: string): Pick<Source, Asked> {
  return {
    async history(name, minutes, above) {
      const query = new URLSearchParams({ name, span: String(minutes) });
      if (above !== undefined) query.set("above", String(above));
      const answer = await ask(`/api/history?${query}`);
      // The server is busy or not well, and will be again.
      if (answer.status >= 500 || answer.status === 429) throw new Error(`server returned HTTP ${answer.status}`);
      return answer.ok ? ((await answer.json()) as WireHistory) : undefined;
    },
    file: (name, stop) => file(ask, address(name, beside), stop),
    video: (name, stop) => video(ask, address(name, beside), stop),
    stream: (name, stop) => stream(ask, name, stop),
    async theme(asked) {
      const answer = await worn(ask, `themes/${parts(asked.use)}?${chosen(asked)}`);
      if (answer?.status === 422) return { why: ((await answer.json()) as WireError).error.say };
      return (await answer?.json()) as WireTheme | undefined;
    },
    themeFile: async ({ use, version }, file) =>
      (await worn(ask, `themes/${parts(use)}/${parts(file)}?${chosen({ use, version })}`))?.blob(),
    async font(name) {
      const path = `fonts/${parts(name)}`;
      // One that never answers is asked again.
      const get = (path: string) => worn(ask, path, { signal: AbortSignal.timeout(LONGEST) });
      const found = (await (await get(path))?.json()) as WireFont | undefined;
      const read = (file: string) => async () => (await get(`${path}/${parts(file)}`))?.blob();
      return (found?.faces ?? []).map((face) => ({ ...face, read: read(face.file) }));
    },
  };
}

export const clock: Source["clock"] = {
  now: Date.now,
  every(ms, tick) {
    const timer = setInterval(tick, ms);
    return () => clearInterval(timer);
  },
};

/** Sends it, and says whether it was done. */
const done = async (path: string, body: unknown, options?: RequestInit) =>
  (await send(path, body, options).catch(() => undefined))?.ok ?? false;
/** Milliseconds an answer is waited for: a plugin's command is only answered when its server has done it. */
const [ANSWERS, OF_PLUGIN] = [10_000, 40_000];

interface Asks {
  /** What is done with an answer that has more in it than that it was done. */
  read?: (answer: Response) => Promise<void>;
  /** Nobody waits for it any more. */
  stop?: AbortSignal;
}

/**
 * Sends what a finger did, and says how it went. It goes out now or never: without a link it isn't sent, and what is on its way when the
 * link is lost is called back, so nothing that was pressed then happens later.
 */
function sender(live: Live) {
  const open = new Set<AbortController>();
  live.onStatus((status) => {
    if (status !== "open") for (const one of open) one.abort("lost");
  });
  return async (
    path: string,
    body: unknown,
    patience = ANSWERS,
    isLast = false,
    { read, stop }: Asks = {},
  ): Promise<Went> => {
    if (live.status() !== "open") return { isDone: false, why: "Disconnected. Reconnect before sending." };
    const mine = new AbortController();
    // The up of a key is said also when the link ends.
    if (!isLast) open.add(mine);
    const timer = setTimeout(() => mine.abort("late"), patience);
    const leave = () => mine.abort("left");
    stop?.addEventListener("abort", leave);
    try {
      const answer = await send(path, body, { signal: mine.signal, keepalive: isLast });
      if (answer.ok) {
        await read?.(answer);
        return { isDone: true };
      }
      const { code, say } = ((await answer.json()) as WireError).error;
      return { isDone: false, why: say, asks: code === "hold" || code === "twice" ? code : undefined };
    } catch {
      const { aborted, reason } = mine.signal;
      if (!aborted) return { isDone: false, why: "Sidegrid isn't responding. Check the connection." };
      const why = reason === "lost" ? "The connection was lost" : "No response";
      return { isDone: false, why: `${why}. Check whether the action took effect before retrying.` };
    } finally {
      clearTimeout(timer);
      stop?.removeEventListener("abort", leave);
      open.delete(mine);
    }
  };
}
/** Milliseconds somebody waits for an alert to go. */
const SOON = 2000;

/** The search in Spotify. A window of the app never has the focus of the keyboard, and any other page can have it. */
function searchOf(say: ReturnType<typeof sender>): Search {
  const PATH = "/api/search";
  return {
    get hasKeyboard() {
      return appHere() === undefined;
    },
    panel: async () => (await import("../engine/over/search.tsx")).SearchPanel,
    async find(card, words, stop) {
      let found: WireFound["found"] | undefined;
      const went = await say(PATH, { card, find: words }, ANSWERS, false, {
        stop,
        read: async (answer) => {
          found = ((await answer.json()) as WireFound).found;
        },
      });
      return stop.aborted ? {} : { found, why: went.why };
    },
    play: (card, uri) => say(PATH, { card, play: uri }),
  };
}

/** `listed` gives the addresses on the user's own network that web pages may be from, as the server says them now. */
export function sourceOf(
  live: Live,
  wonder: Source["wonder"],
  listed: () => string[] = () => [],
  sites?: Sites,
): Source {
  const say = sender(live);
  return {
    values: live,
    clock,
    ...drawnWith(ask, "/api/screen/files"),
    wonder,
    frame: (address) => frameOf(address, listed(), location),
    sites,
    run: (command, last) => say("/api/do", command, command.do.startsWith("pkg.") ? OF_PLUGIN : ANSWERS, last),
    touch: (touch) => say("/api/touch", touch),
    search: searchOf(say),
    answer: (answer) => say("/api/answer", answer),
    connection: live.connection,
    onLost: (listener) => live.onStatus((status) => status === "lost" && listener()),
    seen: (id) => done("/api/seen", { id }, { signal: AbortSignal.timeout(SOON) }),
  };
}
