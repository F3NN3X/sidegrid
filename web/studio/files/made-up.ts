import type { Screen } from "../../formats/types.ts";

// A server, a browser's storage and chance, for the tests of the documents.

type Card = Screen["pages"][0]["cards"][0];
export const card = (id: string): Card => ({ id, widget: "sidegrid/value", at: [0, 0, 1, 1] });
export const start = {
  title: "Desk",
  pages: [
    { id: "one", title: "First", cards: [card("cpu"), card("gpu")] },
    { id: "two", title: "Second", cards: [] },
  ],
} as unknown as Screen;

export const cardsOf = (doc?: Screen) => doc?.pages.flatMap(({ cards }) => cards.map(({ id }) => id)) ?? [];

/** An answer whose body is there at once, so made-up time doesn't run past it. */
export const answer = (status: number, body?: unknown, tag?: string, restored?: string) =>
  ({
    status,
    headers: new Headers({ ...(tag && { etag: `"${tag}"` }), ...(restored && { "sidegrid-restored": restored }) }),
    text: async () => (body === undefined ? "" : JSON.stringify(body)),
  }) as Response;

/**
 * One file with its version, as the server keeps it: the same text has the same version. What `next` holds is done with the next save
 * instead of answering it.
 */
export function madeServer() {
  const known = new Map<string, string>();
  const calls = new Set<() => void>();
  const server = {
    doc: start as Screen | undefined,
    /** All that was asked, the saves among it, and those that were done. */
    asked: 0,
    sent: 0,
    saves: 0,
    isGone: false,
    /** The backup that was put back last. */
    restored: "",
    next: undefined as ((save: () => Response) => Response | Promise<Response>) | undefined,
    refuses: (_doc: Screen) => false,
    onChange: (_version?: string) => {},
    version() {
      const text = JSON.stringify(server.doc);
      if (!known.has(text)) known.set(text, `v${known.size}`);
      return known.get(text) as string;
    },
    put(change: (doc: Screen) => Screen) {
      server.doc = change(server.doc as Screen);
      server.onChange(server.version());
    },
    /** As the app does it when the server was started. */
    back() {
      server.isGone = false;
      for (const call of calls) call();
    },
    onServer(call: () => void) {
      calls.add(call);
      call();
      return () => calls.delete(call);
    },
    async ask(_path: string, { method = "GET", headers, body, signal }: RequestInit = {}): Promise<Response> {
      server.asked += 1;
      await undefined;
      if (server.isGone) throw new TypeError("Failed to fetch");
      if (method === "GET")
        return server.doc
          ? answer(200, server.doc, server.version(), server.restored)
          : answer(404, { error: { code: "missing", say: "" } }, undefined, server.restored);
      server.sent += 1;
      // One that sends without a pause would never let a test end.
      if (server.sent > 1000) return new Promise(() => {});
      const save = () => {
        const given = new Headers(headers);
        const isOther = given.get("sidegrid-restored") !== server.restored;
        const isSame = server.doc
          ? given.get("if-match") === `"${server.version()}"`
          : given.get("if-none-match") === "*";
        if (isOther || !isSame) return answer(409, { error: { code: "stale", say: "" } });
        const doc = JSON.parse(body as string) as Screen;
        if (server.refuses(doc)) return answer(422, { error: { code: "wrong", say: "It has mistakes in it." } });
        server.saves += 1;
        server.put(() => doc);
        return answer(200, { version: server.version(), findings: [] });
      };
      const { next } = server;
      server.next = undefined;
      if (!next) return save();
      const isStopped = new Promise<never>((_, stop) => {
        signal?.addEventListener("abort", () => stop(new DOMException("", "AbortError")));
      });
      return Promise.race([next(save), isStopped]);
    },
  };
  return server;
}

/** A browser's storage, as `Object.keys` sees it. */
export function madeStorage(): Storage {
  const own = (value: unknown) => ({ value, enumerable: false });
  return Object.create(
    {},
    {
      getItem: own(function (this: Record<string, string>, name: string) {
        return this[name] ?? null;
      }),
      setItem: own(function (this: Record<string, string>, name: string, value: string) {
        this[name] = value;
      }),
      removeItem: own(function (this: Record<string, string>, name: string) {
        delete this[name];
      }),
    },
  );
}

/** A made-up run of numbers that is the same each time. */
export function numbers(seed: number) {
  let last = seed;
  return (most: number) => {
    last = (last * 48271) % 2147483647;
    return last % most;
  };
}
