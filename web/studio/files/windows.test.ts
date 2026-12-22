import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Screen } from "../../formats/types.ts";
import { Files } from "./files.ts";
import { answer, card, cardsOf, madeServer, madeStorage, numbers, start } from "./made-up.ts";
import { Unsaved } from "./unsaved.ts";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

type Page = Screen["pages"][0];
const withPages = (doc: Screen, pages: Page[]) => ({ ...doc, pages }) as Screen;

/** Two windows that do anything to one screen, while answers are lost, come late, or the server is gone. */
async function run(seed: number) {
  const next = numbers(seed);
  const one = <T>(list: readonly T[]) => list[next(list.length)] as T;
  const server = madeServer();
  /** Cards that somebody took away, and those that went and it was said. */
  const away = new Set<string>();
  const told = new Set<string>();
  /** All that were ever shown here once something was done. */
  const shown = new Set<string>();
  let made = 0;
  let isActing = false;

  const isRight = (doc?: Screen) => {
    const cards = cardsOf(doc);
    expect(new Set(cards).size, `a card is twice, run ${seed}: ${cards}`).toBe(cards.length);
    return cards;
  };

  const opened = () => {
    const files = new Files(server, new Unsaved(madeStorage(), undefined));
    const file = files.open("screens", "desk");
    let last = file.state();
    file.listen(() => {
      const now = file.state();
      const there = isRight(now.doc);
      for (const id of cardsOf(last.doc).filter((id) => !there.includes(id))) {
        if (isActing) away.add(id);
        else if (!away.has(id)) {
          const about = now.said === last.said ? "" : now.said?.about;
          expect(["left", "dropped"], `${id} went and nobody said so, run ${seed}`).toContain(about);
          told.add(id);
        }
      }
      last = now;
    });
    return { files, file };
  };

  /** Something that is done in the editor. What it takes away it also takes away when it is done again on a newer file. */
  const change = (doc: Screen): ((doc: Screen) => Screen | undefined) => {
    const [page, to] = [one(doc.pages)?.id ?? "none", one(doc.pages)?.id ?? "none"];
    const id = one([...cardsOf(doc), "none"]);
    made += 1;
    const name = `n${made}`;
    const isThere = (now: Screen, id: string) => now.pages.some((one) => one.id === id);
    const taken = (now: Screen, ids: string[]) =>
      now.pages.map((one) => ({ ...one, cards: one.cards.filter((card) => !ids.includes(card.id)) }));
    const put = (pages: Page[], to: string, cards: Page["cards"]) =>
      pages.map((one) => (one.id === to ? { ...one, cards: [...one.cards, ...cards] } : one));
    const found = (now: Screen, id: string) => now.pages.flatMap(({ cards }) => cards).filter((card) => card.id === id);
    const adds = (now: Screen) => (isThere(now, to) ? withPages(now, put(now.pages, to, [card(name)])) : undefined);
    return one([
      adds,
      adds,
      (now) =>
        isThere(now, to) && found(now, id)[0] ? withPages(now, put(taken(now, [id]), to, found(now, id))) : undefined,
      (now) => {
        if (!found(now, id)[0]) return undefined;
        away.add(id);
        return withPages(now, taken(now, [id]));
      },
      // To a new page, with a card that is there.
      (now) => withPages(now, [...taken(now, [id]), { id: name, title: name, cards: found(now, id) }]),
      // A page goes, and its cards to another or with it.
      (now) => {
        const [old] = now.pages.filter((one) => one.id === page);
        if (!old || page === to || !isThere(now, to)) return undefined;
        return withPages(
          now,
          put(
            now.pages.filter((one) => one !== old),
            to,
            old.cards,
          ),
        );
      },
      (now) => {
        const [old] = now.pages.filter((one) => one.id === page);
        if (!old || now.pages.length === 1) return undefined;
        for (const { id } of old.cards) away.add(id);
        return withPages(
          now,
          now.pages.filter((one) => one !== old),
        );
      },
      (now) => withPages(now, now.pages.toReversed()),
      (now) => {
        const title = (one: Page) => (one.id === page ? { ...one, title: name } : one);
        return isThere(now, page) ? withPages(now, now.pages.map(title)) : undefined;
      },
      (now) => {
        const resized = { ...found(now, id)[0], at: [made, 0, 1, 1] } as Page["cards"][0];
        const cards = ({ cards }: Page) => cards.map((one) => (one.id === id ? resized : one));
        return withPages(
          now,
          now.pages.map((one) => ({ ...one, cards: cards(one) })),
        );
      },
    ] satisfies ((doc: Screen) => Screen | undefined)[]);
  };

  const trouble = () => {
    server.next = one<NonNullable<typeof server.next>>([
      (save) => {
        save();
        throw new TypeError("Failed to fetch");
      },
      () => {
        throw new TypeError("Failed to fetch");
      },
      () => answer(500, { error: { code: "failed", say: "" } }),
      (save) => new Promise((done) => setTimeout(() => done(save()), one([100, 14_000, 16_000, 19_000]))),
      (save) => {
        const { status } = save();
        const version = server.version();
        if (status !== 200) return answer(409, { error: { code: "stale", say: "" } });
        return answer(503, { error: { code: "late", say: "Not yet.", version } });
      },
    ]);
  };

  const windows = [opened(), opened()];
  server.onChange = (version) => {
    isRight(server.doc);
    for (const { files } of windows) files.told("screens", "desk", version);
  };
  await vi.advanceTimersByTimeAsync(10);
  for (let i = 0; i < 40; i += 1) {
    const { file } = one(windows);
    if (next(4) === 0) trouble();
    if (next(12) === 0) server.isGone = true;
    else if (server.isGone && next(3) === 0) server.back();
    const { doc } = file.state();
    const what = next(6);
    isActing = true;
    if (what === 0) file.undo();
    else if (what === 1) file.redo();
    else file.change(change(doc as Screen), { isTyped: next(3) === 0 });
    isActing = false;
    for (const id of cardsOf(file.state().doc)) shown.add(id);
    if (next(3) > 0) await vi.advanceTimersByTimeAsync(one([0, 1, 400, 2500, 17_000]));
  }
  server.next = undefined;
  server.back();
  await vi.advanceTimersByTimeAsync(60_000);
  for (const { file } of windows) {
    expect(file.state(), `run ${seed}`).toMatchObject({ is: "saved" });
    expect(file.state().doc, `run ${seed}`).toEqual(server.doc);
  }
  const there = cardsOf(server.doc);
  const all = [...cardsOf(start), ...shown];
  for (const id of all) expect(there.includes(id) || away.has(id) || told.has(id), `${id}, run ${seed}`).toBe(true);
}

it("has no card twice and loses none without a word, whatever two windows do and whichever answers are lost", async () => {
  for (let seed = 1; seed <= 300; seed += 1) await run(seed);
});
