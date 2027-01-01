import { afterEach, describe, expect, it, vi } from "vitest";
import { connectLive, type Live } from "./live";

const URL = "/api/live?display=desk";

/** A small server that plays the live connection, in place of fetch: it sends what a test gives it and keeps what the page posts. */
function fakeServer() {
  const streams: { controller: ReadableStreamDefaultController<Uint8Array>; address: string }[] = [];
  const posted: { path: string; body: { seq: number; names: string[] } }[] = [];
  const encoder = new TextEncoder();
  const raw = (stream: number, text: string) => streams[stream].controller.enqueue(encoder.encode(text));
  const send = (stream: number, event: string, data: unknown) =>
    raw(stream, `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`);
  const answers = {
    type: "text/event-stream",
    post: (_: { seq: number }): Response => new Response(null, { status: 204 }),
  };
  const fetch: typeof globalThis.fetch = async (input, init) => {
    const address = String(input);
    if (init?.method === "POST") {
      const body = JSON.parse(String(init.body));
      posted.push({ path: address, body });
      return answers.post(body);
    }
    let controller: ReadableStreamDefaultController<Uint8Array> | undefined;
    const body = new ReadableStream<Uint8Array>({
      start(c) {
        controller = c;
      },
    });
    if (!controller) throw new Error("no stream");
    streams.push({ controller, address });
    init?.signal?.addEventListener("abort", () => controller?.error(new Error("aborted")));
    send(streams.length - 1, "open", { connection: `c${streams.length}`, version: 1, every: 10000 });
    return new Response(body, { status: 200, headers: { "content-type": answers.type } });
  };
  return {
    fetch,
    streams,
    posted,
    send,
    raw,
    answers,
    lose: (stream: number) => streams[stream].controller.error(new Error("lost")),
  };
}

async function until(what: string, done: () => boolean) {
  for (let i = 0; i < 500 && !done(); i++) await new Promise((r) => setTimeout(r, 20));
  if (!done()) throw new Error(`${what} did not happen in ten seconds`);
}

describe("the live connection", () => {
  let live: Live | undefined;
  afterEach(() => live?.close());

  it("keeps values with their ages, also for the ones that were read late", async () => {
    let clock = 1_000_000;
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => clock });
    await until("the connection", () => server.streams.length === 1);
    const seen: [string, unknown][] = [];
    live.listen("cpu.*", (name, value) => seen.push([name, value]));

    server.send(0, "values", {
      at: 5000,
      full: true,
      set: { "cpu.load": 12, "cpu.temp": 60, "mem.load": 40 },
      late: { "cpu.temp": 2000 },
    });
    await until("the values", () => live?.get("cpu.load") === 12);
    // A prefix hears its own names only.
    expect(seen).toEqual([
      ["cpu.load", 12],
      ["cpu.temp", 60],
    ]);
    clock += 4000;
    // The server says every change, so what it says nothing of is still so.
    expect(live.age("cpu.load")).toBe(0);
    // Read 3 seconds before the message said, by the server's clock.
    expect(live.age("cpu.temp")).toBe(7000);

    // The next message makes everything that is not late current again, and empty is null, not gone.
    clock += 1000;
    server.send(0, "values", { at: 6000, set: { "cpu.load": null } });
    await until("the change", () => live?.get("cpu.load") === null);
    expect(live.age("cpu.load")).toBe(0);
    expect(live.get("mem.load")).toBe(40);
    expect(live.get("nothing.here")).toBeUndefined();
  });

  it("goes on asking for a microphone, and for nothing else, until the display is dark", {
    timeout: 15_000,
  }, async () => {
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch });
    await until("the connection", () => server.streams.length === 1);
    live.listen("cpu.load", () => {});
    await until("the names", () => server.posted.length === 1);
    const mic = "audio.microphone.input-a";
    live.listen(mic, () => {});
    await until("the same names again", () => server.posted.length === 4);
    expect(server.posted.slice(1).map(({ body }) => body.names)).toEqual(Array(3).fill([mic, "cpu.load"]));
    server.send(0, "power", { brightness: 0 });
    await until("without it", () => server.posted.length === 5);
    expect(server.posted[4].body.names).toEqual(["cpu.load"]);
    await new Promise((done) => setTimeout(done, 3300));
    expect(server.posted).toHaveLength(5);
  });

  it("comes back within 3 seconds, keeps what it had while it was gone, and takes all of now again", async () => {
    let clock = 0;
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => clock });
    const states: string[] = [];
    live.onStatus((s) => states.push(s));
    await until("the first connection", () => server.streams.length === 1);
    server.send(0, "values", { at: 100, full: true, set: { a: 1, b: 2 } });
    server.send(0, "sources", { at: 100, full: true, sources: { pc: { state: "ok" } } });
    await until("the values", () => live?.get("b") === 2);

    const lostAt = Date.now();
    server.lose(0);
    await until("the loss", () => live?.status() === "lost");
    // The screen stays: what was held is still there, and getting older.
    clock += 7000;
    expect(live.get("a")).toBe(1);
    expect(live.age("a")).toBe(7000);
    expect(live.sources().pc.state).toBe("ok");

    await until("the second connection", () => server.streams.length === 2);
    expect(Date.now() - lostAt).toBeLessThan(3000);
    server.send(1, "values", { at: 9000, full: true, set: { a: 5 } });
    await until("all of now again", () => live?.get("a") === 5);
    expect(live.get("b")).toBeUndefined();
    expect(states).toEqual(["open", "lost", "open"]);
  });

  it("tells the server which names are listened to, in the address and then beside it", async () => {
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => 0 });
    await until("the connection", () => server.streams.length === 1);
    const stop = live.listen("sensors.*", () => {});
    live.listen("cpu.load", () => {});
    await until("the post", () => server.posted.length >= 1);
    expect(server.posted.at(-1)).toEqual({
      path: "/api/live/c1/names",
      body: { seq: 1, names: ["cpu.load", "sensors.*"] },
    });
    stop();
    await until("the post that follows", () => server.posted.length >= 2);
    expect(server.posted.at(-1)?.body).toEqual({ seq: 2, names: ["cpu.load"] });

    // A connection that comes later has them in its address.
    server.lose(0);
    await until("the second connection", () => server.streams.length === 2);
    expect(decodeURIComponent(server.streams[1].address)).toContain("names=cpu.load");
  });

  it("puts the rows of a list together, and reads a line ending that came in two pieces", async () => {
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => 0 });
    await until("the connection", () => server.streams.length === 1);
    const first = {
      drives: [
        { name: "a", load: 1 },
        { name: "b", load: 2 },
      ],
    };
    server.send(0, "values", { at: 1, full: true, set: first });
    const rows = {
      drives: { key: "name", set: { b: { name: "b", load: 3 }, c: { name: "c", load: 4 } }, gone: ["a"] },
    };
    // The message is cut between the carriage return and the line feed of its first line.
    const text = `event: values\r\ndata: ${JSON.stringify({ at: 2, rows })}\r\n\r\n`;
    const cut = text.indexOf("\r\n") + 1;
    server.raw(0, text.slice(0, cut));
    server.raw(0, text.slice(cut));
    const drives = () => live?.get("drives") as { name: string }[] | undefined;
    await until("the rows", () => drives()?.length === 2);
    expect(live.get("drives")).toEqual([
      { name: "b", load: 3 },
      { name: "c", load: 4 },
    ]);
    server.send(0, "values", { at: 3, rows: { drives: { key: "name", order: ["c", "b"] } } });
    await until("the order", () => drives()?.[0]?.name === "c");
  });

  it("hears every listener once, whatever one does, and lets go of what nobody wants", async () => {
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => 0, keepUnwanted: 60 });
    await until("the connection", () => server.streams.length === 1);
    const errors = vi.spyOn(console, "error").mockImplementation(() => {});
    const heard: unknown[] = [];
    const same = (_: string, value: unknown) => heard.push(value);
    const stopThrower = live.listen("a", () => {
      throw new Error("on purpose");
    });
    const stopFirst = live.listen("a", same);
    server.send(0, "values", { at: 1, full: true, set: { a: 1 } });
    server.send(0, "values", { at: 2, set: { a: 2 } });
    await until("both", () => heard.length >= 2);
    expect(errors).toHaveBeenCalledTimes(1);
    errors.mockRestore();
    // The same function twice is two listens, and stopping one leaves the other.
    const second = live.listen("a", same);
    stopFirst();
    stopFirst();
    server.send(0, "values", { at: 3, set: { a: 3 } });
    await until("the third", () => live?.get("a") === 3);
    expect(heard.at(-1)).toBe(3);
    // Nobody wants a any more: it is let go of after a while.
    second();
    stopThrower();
    await until("the sweep", () => live?.get("a") === undefined);
    live.close();
    const late = vi.fn();
    live.listen("a", late)();
    expect(late).not.toHaveBeenCalled();
  });

  it("hands on what the server says to a display", async () => {
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch });
    const pages: string[] = [];
    const stop = live.on("page", ({ page }) => pages.push(page));
    await until("the connection", () => server.streams.length === 1);
    server.send(0, "page", { page: "one", why: "start", locked: false });
    server.send(0, "alert", { lit: [] });
    await until("the page", () => pages.length === 1);
    stop();
    server.send(0, "page", { page: "two", why: "rule", locked: false });
    server.send(0, "values", { at: 1, full: true, set: { a: 1 } });
    await until("what came after it", () => live?.get("a") === 1);
    expect(pages).toEqual(["one"]);
  });

  it("asks for a name that was refused only when the screen is another one", async () => {
    const server = fakeServer();
    server.answers.post = () => new Response(null, { status: 403 });
    live = connectLive({ url: URL, fetch: server.fetch, retry: () => 10 });
    await until("the connection", () => server.streams.length === 1);
    server.send(0, "screen", { version: "1" });
    await new Promise((r) => setTimeout(r, 100));
    live.listen("calendar.next", () => {});
    await until("the request", () => server.posted.length === 1);
    server.send(0, "screen", { version: "1" });
    await new Promise((r) => setTimeout(r, 150));
    expect(server.posted.length).toBe(1);
    server.lose(0);
    await until("another connection", () => server.streams.length === 2);
    expect(server.streams[1].address).not.toContain("calendar");
    server.send(1, "screen", { version: "2" });
    await until("it is asked for again", () => server.posted.length === 2);
  });

  it("goes on asking for the others when the server refuses some, and doesn't say which", async () => {
    const server = fakeServer();
    const bad = ["n7", "n23"];
    server.answers.post = (body) =>
      new Response(null, {
        status: (body as unknown as { names: string[] }).names.some((n) => bad.includes(n)) ? 403 : 204,
      });
    const errors = vi.spyOn(console, "error").mockImplementation(() => {});
    live = connectLive({ url: URL, fetch: server.fetch });
    const all = Array.from({ length: 30 }, (_, i) => `n${i}`);
    for (const name of all) live.listen(name, () => {});
    const good = all.filter((name) => !bad.includes(name)).sort();
    await until("all the good ones", () => String(server.posted.at(-1)?.body.names) === String(good));
    expect(server.posted.length).toBeLessThan(25);
    expect(errors).toHaveBeenCalledTimes(2);
    errors.mockRestore();
  });

  it("lets go of each name after its own while", async () => {
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => 0, keepUnwanted: 300 });
    await until("the connection", () => server.streams.length === 1);
    const stopFirst = live.listen("a", () => {});
    const stopSecond = live.listen("b", () => {});
    server.send(0, "values", { at: 1, full: true, set: { a: 1, b: 2 } });
    await until("the values", () => live?.get("b") === 2);
    stopFirst();
    await new Promise((r) => setTimeout(r, 200));
    const stopped = Date.now();
    stopSecond();
    await until("the first to go", () => live?.get("a") === undefined);
    await until("the second to go", () => live?.get("b") === undefined);
    expect(Date.now() - stopped).toBeGreaterThanOrEqual(295);
  });

  it("has what a page showed last stand in until the server says what it is by now", async () => {
    let clock = 9000;
    const server = fakeServer();
    live = connectLive({ url: URL, fetch: server.fetch, now: () => clock, retry: () => 10, standIn: 200 });
    await until("the connection", () => server.streams.length === 1);
    const names = ["empty", "fresh", "gone", "late"];
    const all = (value: unknown) => Object.fromEntries(names.map((name) => [name, value]));
    const listen = () => names.map((name) => live?.listen(name, () => {}));
    const values = () => names.map((name) => live?.get(name));
    let stops = listen();
    await until("the names", () => server.posted.length === 1);
    server.send(0, "values", { at: 1, full: true, set: all(1) });
    await until("the values", () => live?.get("late") === 1);
    // One that is listened to again before the server was told goes on as it was.
    stops[1]?.();
    stops[1] = live.listen("fresh", () => {});
    expect(live.isKept("fresh")).toBe(false);
    for (const stop of stops) stop?.();
    await until("no names", () => server.posted.length === 2);
    // A connection that is another one meanwhile takes nothing away.
    server.lose(0);
    await until("another connection", () => server.streams.length === 2);
    server.send(1, "values", { at: 2, full: true, set: { other: 1 } });
    await until("its values", () => live?.get("other") === 1);
    clock += 60_000;
    stops = listen();
    // What came before anybody asked is as it was said, whether the server says it again or not.
    live.listen("other", () => {});
    expect(live.isKept("other")).toBe(false);
    expect([values(), names.every((name) => live?.isKept(name))]).toEqual([[1, 1, 1, 1], true]);
    await until("the names again", () => server.posted.length === 3);
    // What is only read for a page is empty at first.
    server.send(1, "values", { at: 3, set: { fresh: 2, empty: null, late: null } });
    await until("the new one", () => live?.get("fresh") === 2);
    expect([values(), live.isKept("fresh")]).toEqual([[1, 2, 1, 1], false]);
    server.send(1, "values", { at: 4, set: { late: 3 } });
    await until("what stays empty", () => live?.get("empty") === null);
    expect(values()).toEqual([null, 2, undefined, 3]);
    expect(live.get("other")).toBe(1);
    // Back at once, and the server says nothing because nothing is another: what there is is so, and not old.
    for (const stop of stops) stop?.();
    await until("no names again", () => server.posted.length === 4);
    listen();
    await until("the wait is over", () => live?.isKept("late") === false);
    expect([live.get("late"), live.age("late")]).toEqual([3, 0]);
  });

  it("counts an answer that is no event stream as a failed try, and sends the names again with a higher number", async () => {
    const server = fakeServer();
    server.answers.type = "text/html";
    live = connectLive({ url: URL, fetch: server.fetch, now: () => 0, retry: () => 10 });
    await until("two tries", () => server.streams.length >= 2);
    expect(live.status()).toBe("lost");
    server.answers.type = "text/event-stream";
    await until("open", () => live?.status() === "open");
    let refused = false;
    server.answers.post = ({ seq }) => {
      if (refused) return new Response(null, { status: 204 });
      refused = true;
      return new Response(JSON.stringify({ seq: seq + 5 }), { status: 409 });
    };
    live.listen("cpu.*", () => {});
    await until("the second request", () => server.posted.length >= 2);
    const [first, second] = server.posted.map((p) => p.body.seq);
    expect(second).toBeGreaterThan(first + 5);
  });
});
