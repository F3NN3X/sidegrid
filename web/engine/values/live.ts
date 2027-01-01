// The page's side of GET /api/live: connects, comes back within 3 seconds, keeps the last values with their ages, and tells the
// server which names somebody listens to. No React: a hook is made of listen and get.
import type {
  WireLive,
  WireLiveNames,
  WireLiveOpen,
  WireLivePower,
  WireLiveScreen,
  WireLiveSources,
  WireLiveValues,
  WireRows,
  WireSourceState,
} from "../../formats/types";

import { isMicrophone } from "./microphone";

export type LiveStatus = "connecting" | "open" | "lost";
export type Listener = (name: string, value: unknown) => void;
/**
 * What the server says to a display, beside the values: all of them when it connects, and each again when it changes. The studio hears
 * `files`, `moved` and `restored` alone.
 */
export type DisplayEvent =
  | "page"
  | "screen"
  | "alert"
  | "island"
  | "power"
  | "setup"
  | "pair"
  | "reload"
  | "name"
  | "failed"
  | "asks"
  | "files"
  | "moved"
  | "restored";

export interface LiveOptions {
  /** The address of the connection, with its display: /api/live?display=desk. */
  url: string;
  /** The page's clock, in milliseconds. */
  now?: () => number;
  /** Milliseconds to wait before trying again, after this many tries that failed. */
  retry?: (failed: number) => number;
  /** Milliseconds without a word (the server says how often it speaks) before the connection is taken for dead. */
  silence?: number;
  /** Milliseconds that a value nobody listens to any more is kept: a page that comes back is drawn with what it showed last. */
  keepUnwanted?: number;
  /** Milliseconds that such a value stands in for what the server is asked for again. */
  standIn?: number;
  fetch?: typeof fetch;
}

export interface Live {
  /** A name, or a prefix such as sensors.* or * for all. Called for what is held now, and for every change. Returns how to stop. */
  listen(pattern: string, listener: Listener): () => void;
  /** The value held: undefined when the server has not said, null when it is empty. */
  get(name: string): unknown;
  /**
   * Milliseconds since the value was current, or undefined when none is held. 0 while the connection is there, unless the server
   * said that it is late: it says every change, so what it says nothing of is still so.
   */
  age(name: string): number | undefined;
  /** Whether the value is from the last time somebody listened, and the server hasn't said yet what it is by now. */
  isKept(name: string): boolean;
  sources(): Readonly<Record<string, WireSourceState>>;
  /** How one of them is doing. */
  state(source: string): string | undefined;
  /** Called when any is doing otherwise. Returns how to stop. */
  onStates(listener: () => void): () => void;
  /** Called for every such event from now on. Returns how to stop. */
  on<E extends DisplayEvent>(event: E, listener: (data: NonNullable<WireLive[E]>) => void): () => void;
  status(): LiveStatus;
  /** The id of the connection there is, for what is held to it. */
  connection(): string | undefined;
  onStatus(listener: (status: LiveStatus) => void): () => void;
  close(): void;
}

interface Held {
  value: unknown;
  /** When it was read, by the page's clock, if that was before the message that has it. */
  late?: number;
  /** When the last one stopped listening to it, by the page's clock. Left out: somebody does, or nobody ever did. */
  left?: number;
  /** The server said that it is empty while this stood in: what is only read for a page comes a moment later. */
  isEmpty?: boolean;
}

/** Wait 0.5, 1, 2 and then 3 seconds, each a fifth shorter or longer by chance. */
const wait = (failed: number) => Math.min(500 * 2 ** failed, 3000) * (0.8 + Math.random() * 0.4);
/** Three times what the server says, until it says. */
const SILENCE = 30_000;
/** An open connection has to last this long before the waiting starts over. */
const WELL = 10_000;
/** A day: the page is loaded anew each night. */
const KEPT = 24 * 3_600_000;
const STANDS_IN = 1500;
/** Somebody who turns pages fast is back before the server let go of a value, and then it says nothing of one that is still so. */
const JUST_LEFT = 30_000;
/** Milliseconds in which the names of all cards of a page are collected. */
const TOGETHER = 10;
/** What is read of an event that does not end. */
const LARGEST_EVENT = 8 * 1024 * 1024;
const MOST_NAMES = 2000;
/** A microphone is closed when no page has asked for it for 8 seconds, so one that is seen does it again this often. */
const RENEW = 3000;
/** What the server says when it won't have one of the names: no name of a value, or none that this display may see. */
const REFUSES = new Set([403, 422]);
/** A longer list of names is not put in the address. */
const LONGEST_QUERY = 1800;

export const matches = (pattern: string, name: string) =>
  pattern === "*" || pattern === name || (pattern.endsWith(".*") && name.startsWith(pattern.slice(0, -1)));

/** The rows of a list that the page has, with what a rows message says changed (see WireLiveValues.rows). */
function putRows(have: unknown[], change: WireRows): unknown[] {
  const byKey = new Map<string, unknown>();
  for (const row of have) byKey.set(String((row as Record<string, unknown>)[change.key]), row);
  for (const key of change.gone ?? []) byKey.delete(key);
  for (const [key, row] of Object.entries(change.set ?? {})) byKey.set(key, row);
  if (!change.order) return [...byKey.values()];
  return change.order.flatMap((key) => (byKey.has(key) ? [byKey.get(key)] : []));
}

export function connectLive(options: LiveOptions): Live {
  const now = options.now ?? Date.now;
  const retry = options.retry ?? wait;
  const keepUnwanted = options.keepUnwanted ?? KEPT;
  const standIn = options.standIn ?? STANDS_IN;
  const request = options.fetch ?? fetch;
  const path = options.url.split("?")[0];

  const held = new Map<string, Held>();
  // When each value that nobody listens to any more is let go.
  const leaving = new Map<string, number>();
  // Until when each value that is from the last time stands in for what it is by now.
  const standing = new Map<string, number>();
  let sources: Record<string, WireSourceState> = {};
  // When the last message came: every value in it that is not late was current then.
  let heard = now();
  // Whether the server has told all of now on the connection there is.
  let current = false;
  const wanted = new Map<string, Set<{ listener: Listener }>>();
  const complained = new WeakSet<Listener>();
  const eventListeners = new Map<string, Set<(data: never) => void>>();
  const stateListeners = new Set<() => void>();
  const statusListeners = new Set<(status: LiveStatus) => void>();
  let status: LiveStatus = "connecting";
  let connection: string | undefined;
  let silence = options.silence ?? SILENCE;
  let told = "";
  let read: { of: string; names: string[] } = { of: "", names: [] };
  // The names the server gave, and those it refused, which are not asked for again until the screen is another one.
  const given = new Set<string>();
  const refused = new Set<string>();
  // How many it never gave are asked for at once: half as many each time it refuses them, so the one it won't have is found.
  let most = Number.POSITIVE_INFINITY;
  let screen: string | undefined;
  let seq = 0;
  let failed = 0;
  let postFailed = 0;
  let openSince: number | undefined;
  let closed = false;
  // The next connection asks for no names in its address, because the server refused them there.
  let isBare = false;
  // The display is dark.
  let isDark = false;
  let abort: AbortController | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let posting: ReturnType<typeof setTimeout> | undefined;
  let renewing: ReturnType<typeof setTimeout> | undefined;
  let sweeping: ReturnType<typeof setTimeout> | undefined;
  let settling: ReturnType<typeof setTimeout> | undefined;

  const setStatus = (next: LiveStatus) => {
    if (next === status) return;
    status = next;
    for (const listener of statusListeners) listener(next);
  };

  const names = () => {
    let room = most;
    const isSeen = !isDark && globalThis.document?.hidden !== true;
    const isAsked = (name: string) => !refused.has(name) && (isSeen || !isMicrophone(name));
    const all = [...wanted.keys()].filter(isAsked).sort();
    const list = all.filter((name) => given.has(name) || room-- > 0);
    return list.length > MOST_NAMES && !refused.has("*") ? ["*"] : list.slice(0, MOST_NAMES);
  };
  const isWanted = (name: string) => [...wanted.keys()].some((pattern) => matches(pattern, name));

  /** Whether the server was told of it and goes on saying what it is. */
  const isTold = (name: string) => {
    if (read.of !== told) read = { of: told, names: told === "" ? [] : JSON.parse(told) };
    return read.names.some((pattern) => matches(pattern, name));
  };

  /** What was said to be empty is so by now. What the server says nothing of it doesn't have. */
  function settle() {
    clearTimeout(settling);
    settling = undefined;
    const changed: string[] = [];
    for (const [name, until] of standing) {
      if (until > Date.now()) {
        settling = setTimeout(settle, until - Date.now());
        break;
      }
      standing.delete(name);
      const entry = held.get(name);
      if (!entry) continue;
      if (entry.isEmpty) held.set(name, { value: null });
      else if (current && now() - (entry.left ?? 0) > JUST_LEFT) held.delete(name);
      changed.push(name);
    }
    for (const name of changed) notify(name, held.get(name)?.value ?? null);
  }

  /** A listener that throws is said once, and the others still hear. */
  const call = (listener: Listener, name: string, value: unknown) => {
    try {
      listener(name, value);
    } catch (error) {
      if (complained.has(listener)) return;
      complained.add(listener);
      console.error("A listener of the live connection threw:", error);
    }
  };

  const notify = (name: string, value: unknown) => {
    for (const [pattern, entries] of wanted)
      if (matches(pattern, name)) for (const { listener } of entries) call(listener, name, value);
  };

  /** The server took all of these: the next time there can be more that are new. */
  function took(list: string[]) {
    for (const name of list) given.add(name);
    most *= 2;
  }

  /** It refused them for one of them, and doesn't say which. The others are still asked for. Whether there is anything left to try. */
  function refuse(list: string[]): boolean {
    const isNew = list.filter((name) => !given.has(name));
    // It gave all of them before, so its rules are others now.
    if (isNew.length === 0) given.clear();
    if (isNew.length === 1) {
      refused.add(isNew[0]);
      console.error(`The server doesn't give ${isNew[0]}.`);
    }
    most = Math.max(Math.ceil((isNew.length || list.length) / 2), 1);
    return list.length > 0;
  }

  function onValues(data: WireLiveValues) {
    const offset = now() - data.at;
    heard = now();
    const changed = new Set<string>();
    if (data.full) {
      current = true;
      for (const name of [...held.keys()]) {
        // It wasn't asked for what was on a page before, and is kept for when that comes back.
        const isForLater = leaving.has(name) && held.get(name)?.left !== undefined;
        if (!(name in (data.set ?? {})) && !isForLater) {
          held.delete(name);
          leaving.delete(name);
          standing.delete(name);
          changed.add(name);
        }
      }
    }
    for (const [name, value] of Object.entries(data.set ?? {})) {
      const before = held.get(name);
      if (value === null && !data.full && before && standing.has(name)) {
        before.isEmpty = true;
        continue;
      }
      standing.delete(name);
      held.set(name, { value, left: leaving.has(name) && before?.left !== undefined ? now() : undefined });
      changed.add(name);
    }
    for (const [name, change] of Object.entries(data.rows ?? {})) {
      const entry = held.get(name);
      // Rows can only be put into a list that is there: without one, the next whole list is waited for.
      if (!Array.isArray(entry?.value) || name in (data.set ?? {})) continue;
      entry.value = putRows(entry.value, change);
      entry.late = undefined;
      changed.add(name);
    }
    // A value that was read earlier than the message says when, and that stays so until it is sent again.
    for (const [name, at] of Object.entries(data.late ?? {})) {
      const entry = held.get(name);
      if (entry) entry.late = at + offset;
    }
    for (const name of changed) notify(name, held.get(name)?.value ?? null);
    letGo(changed);
  }

  function onSources(data: WireLiveSources) {
    sources = data.full ? { ...data.sources } : { ...sources, ...data.sources };
    heard = now();
    for (const listener of stateListeners) listener();
  }

  function onMessage(event: string, text: string) {
    let data: unknown;
    try {
      data = JSON.parse(text);
    } catch {
      return;
    }
    if (event === "open") {
      const open = data as WireLiveOpen;
      connection = open.connection;
      silence = options.silence ?? (Number.isFinite(open.every) ? Math.max(open.every * 3, 1000) : SILENCE);
      openSince = Date.now();
      setStatus("open");
      sendNames();
    } else if (event === "values") onValues(data as WireLiveValues);
    else if (event === "sources") onSources(data as WireLiveSources);
    else {
      if (event === "power") {
        isDark = (data as WireLivePower).brightness === 0;
        sendNames();
      }
      const version = event === "screen" ? (data as WireLiveScreen).version : screen;
      if (version !== screen) {
        screen = version;
        refused.clear();
        given.clear();
        most = Number.POSITIVE_INFINITY;
        schedulePost();
      }
      for (const listener of eventListeners.get(event) ?? []) listener(data as never);
    }
  }

  /** Tells the server which names are wanted now, when that is not what it was told, or `isAgain`. */
  function sendNames(isAgain = false) {
    const list = names();
    clearTimeout(renewing);
    if (!closed && list.some(isMicrophone)) renewing = setTimeout(() => sendNames(true), RENEW);
    const current = JSON.stringify(list);
    const sentTo = connection;
    if (!sentTo || (current === told && !isAgain)) return;
    const before = told;
    told = current;
    const body: WireLiveNames = { seq: ++seq, names: list };
    const again = () => {
      // Not told after all: the same is sent again, waiting longer each time, unless the connection it was for is gone.
      if (closed || connection !== sentTo) return;
      told = "";
      clearTimeout(posting);
      posting = setTimeout(() => {
        posting = undefined;
        sendNames();
      }, retry(postFailed++));
    };
    request(`${path}/${encodeURIComponent(sentTo)}/names`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    })
      .then(async (response) => {
        if (response.status === 409) {
          // Another request got there first: send again with a number above the server's.
          const theirs = ((await response.json().catch(() => ({}))) as { seq?: number }).seq;
          if (typeof theirs === "number") seq = Math.max(seq, theirs);
          again();
        } else if (REFUSES.has(response.status)) {
          if (refuse(list) && connection === sentTo) {
            if (told === current) told = before;
            schedulePost();
          }
        } else if (response.ok) {
          postFailed = 0;
          took(list);
          // Those there was no room for.
          schedulePost();
        } else again();
      })
      .catch(again);
  }

  function schedulePost() {
    if (!closed && posting === undefined)
      posting = setTimeout(() => {
        posting = undefined;
        sendNames();
      }, TOGETHER);
  }

  /** What nobody listens to is let go, each after its own while: a page that listens again soon finds it still there. */
  function letGo(names: Iterable<string>, wasHeard = false) {
    for (const name of names)
      if (held.has(name) && !leaving.has(name) && !isWanted(name)) {
        leaving.set(name, Date.now() + keepUnwanted);
        // One that nobody said anything of since the last time is as old as it was then.
        if (wasHeard && !standing.has(name)) (held.get(name) as Held).left = now();
        standing.delete(name);
      }
    if (leaving.size === 0 || sweeping !== undefined || closed) return;
    // They came in the order in which they leave.
    const [first] = leaving.values();
    sweeping = setTimeout(
      () => {
        sweeping = undefined;
        for (const [name, when] of leaving) {
          if (when > Date.now()) break;
          leaving.delete(name);
          held.delete(name);
        }
        letGo([]);
      },
      Math.max(first - Date.now(), 0),
    );
  }

  async function connect() {
    const mine = new AbortController();
    abort = mine;
    const query = new URLSearchParams(options.url.split("?")[1] ?? "");
    const list = names();
    const isAsked = !isBare && list.join(",").length < LONGEST_QUERY;
    if (list.length > 0 && isAsked) query.set("names", list.join(","));
    told = JSON.stringify(isAsked ? list : []);
    isBare = false;
    connection = undefined;
    openSince = undefined;
    let dead: ReturnType<typeof setTimeout> | undefined;
    const quiet = () => {
      clearTimeout(dead);
      dead = setTimeout(() => mine.abort(), silence);
    };
    let reader: ReadableStreamDefaultReader<Uint8Array> | undefined;
    try {
      quiet();
      const response = await request(`${path}?${query}`, {
        signal: mine.signal,
        headers: { accept: "text/event-stream" },
      });
      // It is asked again without any, and then for them one by one.
      isBare = isAsked && REFUSES.has(response.status) && refuse(list);
      if (response.ok && isAsked) took(list);
      if (!response.ok || !response.body) throw new Error(`the server says ${response.status}`);
      if (!response.headers.get("content-type")?.startsWith("text/event-stream"))
        throw new Error("the answer is not an event stream");
      reader = response.body.getReader();
      const decoder = new TextDecoder();
      let pending = "";
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        quiet();
        // A line ending may come in two pieces, so it is the whole of what is waiting that is made one kind.
        pending = (pending + decoder.decode(value, { stream: true })).replaceAll("\r\n", "\n");
        if (pending.length > LARGEST_EVENT) throw new Error("an event that does not end");
        for (let end = pending.indexOf("\n\n"); end >= 0; end = pending.indexOf("\n\n")) {
          const block = pending.slice(0, end);
          pending = pending.slice(end + 2);
          let event = "message";
          const lines: string[] = [];
          for (const line of block.split("\n")) {
            if (line.startsWith("event:")) event = line.slice(6).trim();
            else if (line.startsWith("data:")) lines.push(line.slice(5).replace(/^ /, ""));
          }
          if (lines.length) onMessage(event, lines.join("\n"));
        }
      }
    } catch {
      // Lost, or told to stop: either way it is tried again below.
    } finally {
      clearTimeout(dead);
      // Nothing is left open: not the reader, and not the request.
      reader?.cancel().catch(() => {});
      mine.abort();
    }
    current = false;
    if (closed) return;
    // The waiting starts over only after a connection that lasted.
    if (openSince !== undefined && Date.now() - openSince >= WELL) failed = 0;
    if (isBare) {
      timer = setTimeout(connect, 0);
      return;
    }
    setStatus("lost");
    timer = setTimeout(connect, retry(failed++));
  }

  const onSeen = () => sendNames();
  globalThis.document?.addEventListener("visibilitychange", onSeen);
  void connect();

  /** It was let go of, and the server was told so: nobody knows what it is by now. */
  const isLast = (name: string) => leaving.has(name) && held.get(name)?.left !== undefined && !isTold(name);

  return {
    isKept: (name) => standing.has(name) || isLast(name),
    listen(pattern, listener) {
      if (closed) return () => {};
      const mine = { listener };
      const entries = wanted.get(pattern) ?? new Set();
      const isNew = !wanted.has(pattern);
      entries.add(mine);
      wanted.set(pattern, entries);
      for (const [name, { value }] of held) {
        if (!matches(pattern, name)) continue;
        if (isLast(name)) {
          standing.set(name, Date.now() + standIn);
          settling ??= setTimeout(settle, standIn);
        }
        leaving.delete(name);
        call(listener, name, value);
      }
      if (isNew) schedulePost();
      return () => {
        entries.delete(mine);
        if (entries.size === 0 && wanted.get(pattern) === entries) {
          wanted.delete(pattern);
          schedulePost();
          letGo(held.keys(), true);
        }
      };
    },
    get: (name) => held.get(name)?.value,
    age(name) {
      const entry = held.get(name);
      if (entry === undefined) return undefined;
      return entry.late === undefined && current ? 0 : now() - (entry.late ?? heard);
    },
    sources: () => sources,
    state: (source) => sources[source]?.state,
    onStates(listener) {
      stateListeners.add(listener);
      return () => stateListeners.delete(listener);
    },
    on(event, listener) {
      const listeners = eventListeners.get(event) ?? new Set();
      listeners.add(listener);
      eventListeners.set(event, listeners);
      return () => listeners.delete(listener);
    },
    status: () => status,
    connection: () => (status === "open" ? connection : undefined),
    onStatus(listener) {
      statusListeners.add(listener);
      return () => statusListeners.delete(listener);
    },
    close() {
      closed = true;
      globalThis.document?.removeEventListener("visibilitychange", onSeen);
      clearTimeout(timer);
      clearTimeout(posting);
      clearTimeout(renewing);
      clearTimeout(sweeping);
      clearTimeout(settling);
      abort?.abort();
    },
  };
}
