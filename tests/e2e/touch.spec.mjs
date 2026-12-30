import { expect, test } from "@playwright/test";
import { madeUpDisplay } from "./made-up-display.mjs";

const card = (id, widget, at, more) => ({ id, widget: `mine/${widget}`, at, ...more });
const widget = (view, more) => ({ format: 1, title: "Mine", icon: "cpu", view, ...more });
const key = (button, tap, more) => ({ button, tap, ...more });
const keys = widget({
  row: [
    key("Good", { do: "made.good", with: { how: "{made.word}" } }),
    key("Bad", [{ do: "made.bad" }, { do: "made.good", with: { how: "after" } }]),
    key("Held", { do: "made.held" }),
    key("Twice", { do: "made.twice" }),
    key("Deck", { do: "deck.press", with: { deck: "sidegrid-1", key: "4" } }),
    key("More", {
      keys: [
        { title: "Other", tap: { do: "made.good", with: { how: "other" } } },
        { title: "Deeper", tap: { keys: [{ title: "Deepest", tap: { do: "made.good" } }] } },
      ],
    }),
    key("Open", { do: "programs.start", with: { program: "one" } }),
    key("Long", undefined, { hold: { do: "made.good", with: { how: "long" } } }),
  ],
});
const slides = widget({
  row: [
    { fader: "made.level", do: "made.set", with: { of: "one" }, grow: 1 },
    { toggle: "made.on", do: "made.turn" },
    { bar: "made.level", do: "made.set", with: { of: "{made.word}" }, grow: 3 },
    { number: "made.loud", live: true, dragged: "made.level", size: "S" },
  ],
});
const rows = widget(
  {
    repeat: "made.rows",
    as: { col: [{ text: "{item.name}" }], box: "tile", tap: { remember: { open: "{item.key}" } } },
  },
  {
    my: { open: "" },
    details: {
      open: "my.open",
      from: "made.rows",
      title: "About {item.name}",
      view: { stat: "item.temp" },
      opens: [{ id: "hot", title: "When hot", when: { value: "item.temp", above: 80 }, seconds: 5 }],
    },
  },
);
/** More rows than there is room for, and a text under them. */
const many = widget({
  col: [
    {
      repeat: "made.many",
      overflow: "scroll",
      as: { col: [{ text: "{item.name}" }], box: "tile", tap: { do: "made.good", with: { how: "{item.name}" } } },
    },
    { text: "Plain" },
  ],
});
const screen = {
  format: 1,
  title: "Desk",
  size: { width: 1000, height: 500 },
  grid: { columns: 2, rows: 2, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [
        card("keys", "keys", [0, 0, 2, 1]),
        card("slides", "slides", [0, 1, 1, 1]),
        card("rows", "rows", [1, 1, 1, 1], { tap: { do: "made.good", with: { how: "card" } } }),
      ],
    },
    { id: "two", title: "Two", cards: [card("others", "many", [0, 0, 2, 2])] },
  ],
};
const row = (name, temp) => ({ id: name.toLowerCase(), name, temp });
const LIST = { type: "list", key: "id", fields: { id: { type: "id" }, name: { type: "text" }, temp: {} } };
const text = { how: "text" };
const commands = {
  "made.good": { title: "Good", with: text },
  "made.bad": { title: "Bad" },
  "made.held": { title: "Held", confirm: "hold" },
  "made.twice": { title: "Twice", confirm: "twice" },
  "made.live": { title: "Start the stream", confirm: "hold" },
  "scenes.run": { title: "Run scene", with: { scene: "text" } },
  "made.set": { title: "Set", with: { of: "text", value: "number" } },
  "made.turn": { title: "Turn" },
  "programs.start": { title: "Open", with: { program: "text" } },
};

/** More than there is room for on a low page. */
const ASKED = ["Say this first?", ...Array.from({ length: 30 }, (_, i) => `${i} ${"long ".repeat(40)}`)].join("\n");

/** Nothing here is anybody's: the server is made up too, and only writes down what it is sent. */
async function opened(page, { scripts = {}, ...of } = {}) {
  let wait;
  const display = await madeUpDisplay({
    screen: of.screen ?? screen,
    widgets: of.widgets ?? { "mine/keys": keys, "mine/slides": slides, "mine/rows": rows, "mine/many": many },
    scripts,
    known: {
      "made.word": { type: "text" },
      "made.level": { unit: "%", min: 0, max: 100, format: "int" },
      "made.loud": { unit: "dB", min: -60, max: 0 },
      "made.on": { type: "bool" },
      "made.rows": LIST,
      "made.many": LIST,
    },
    values: {
      "made.word": "word",
      "made.level": 20,
      "made.loud": -18,
      "made.on": false,
      "made.rows": [row("Cold", 20), row("Hot", 90)],
      "made.many": Array.from({ length: 40 }, (_, i) => row(`Row ${i}`, i)),
    },
    more: { commands, display: { dots: true, ...of.display } },
    said: async (_, { do: command, confirmed }) => {
      await wait;
      if (command === "scenes.run" && !confirmed) return [428, { error: { code: "twice", say: ASKED } }];
      return command === "made.bad" ? [502, { error: { code: "failed", say: "The box said no." } }] : [202];
    },
  });
  await page.setViewportSize(screen.size);
  await page.goto(display.address);
  await expect(page.locator(".body[data-fitted]")).toHaveCount((of.screen ?? screen).pages[0].cards.length);
  const client = await page.context().newCDPSession(page);
  const touch = (type, ...touchPoints) => client.send("Input.dispatchTouchEvent", { type, touchPoints });
  const at = async (locator, share = 0.5) => {
    const { x, y, width, height } = await locator.boundingBox();
    return { x: x + width / 2, y: y + height * share };
  };
  const button = (name) => page.getByRole("button", { name, exact: true });
  return {
    display,
    touch,
    at,
    button,
    tap: async (locator) => {
      await touch("touchStart", await at(locator));
      await touch("touchEnd");
      // Nobody taps faster, and a touch that comes sooner is taken for a finger that bounces.
      await pause(90);
    },
    /** The server doesn't answer to what is dragged until then. Gives what has it answer. */
    waits: () => {
      const { promise, resolve } = Promise.withResolvers();
      wait = promise;
      return resolve;
    },
    /** The pages a finger turned to. */
    turned: () => display.sent.flatMap(([, { page }]) => page ?? []),
    done: () => display.sent.filter(([path]) => path === "/api/do").map(([, body]) => body),
    down: page.locator("[data-pressed]"),
    words: page.locator(".words-of > p"),
  };
}

const pause = (ms) => new Promise((done) => setTimeout(done, ms));

test("a key is down at once, does what its command asks for, and says how it went", async ({ page }) => {
  const { display, touch, at, tap, button, done, down, words, turned } = await opened(page);
  try {
    // In the same frame as the finger, and not after an answer.
    await touch("touchStart", await at(button("Good")));
    await expect(down).toHaveCount(1);
    expect(done()).toEqual([]);
    await touch("touchEnd");
    await expect.poll(done).toEqual([{ do: "made.good", with: { how: "word" } }]);
    await expect(down).toHaveCount(0);

    await tap(button("Bad"));
    await expect(words).toHaveText("The box said no. Remaining actions skipped.");
    await expect(words).toHaveCount(0);
    expect(done()).toHaveLength(2);

    // Let go early, and held.
    const held = await at(button("Held"));
    await touch("touchStart", held);
    await pause(400);
    await touch("touchEnd");
    await expect(words).toHaveText("Press and hold");
    await pause(800);
    expect(done()).toHaveLength(2);
    await touch("touchStart", held);
    await expect.poll(() => done().slice(2)).toEqual([{ do: "made.held", confirmed: true }]);
    await touch("touchEnd");

    await tap(button("Twice"));
    await expect(words).toHaveText("Tap again to confirm");
    expect(done()).toHaveLength(3);
    await tap(button("Twice"));
    await expect.poll(() => done().slice(3)).toEqual([{ do: "made.twice", confirmed: true }]);

    await tap(button("More"));
    await tap(button("Other"));
    await expect.poll(() => done().slice(4)).toEqual([{ do: "made.good", with: { how: "other" } }]);
    const panel = page.locator(".panel");
    await expect(panel).toHaveCount(0);

    // Keys in keys go with Escape, and with their page.
    for (const go of [() => page.keyboard.press("Escape"), () => display.show("two")]) {
      await tap(button("More"));
      await expect(panel.locator('[data-part="title"]')).toHaveText("More");
      await tap(button("Deeper"));
      await expect(panel.locator('[data-part="title"]')).toHaveText("Deeper");
      await expect(button("Deepest")).toBeVisible();
      await page.locator(".panel .close").focus();
      await go();
      await expect(panel).toHaveCount(0);
    }
    // A row that is scrolled out of its list lies under this text, and isn't meant.
    await expect(page.locator('[data-card="others"] .body[data-fitted]')).toHaveCount(1);
    await tap(page.getByText("Plain"));
    await tap(page.getByText("Row 1", { exact: true }));
    await expect.poll(() => done().slice(5)).toEqual([{ do: "made.good", with: { how: "Row 1" } }]);
    display.show("one");
    await expect(button("Good")).toBeVisible();

    // A display that is all dark is only lit by a finger, whoever made it dark. That one presses nothing, also when it is lit under it.
    display.say("power", { brightness: 0, idle: false });
    await expect(page.locator(".veil")).toHaveCSS("opacity", "1");
    const before = display.sent.length;
    await touch("touchStart", await at(button("Good")));
    await expect.poll(() => display.sent.slice(before)).toEqual([["/api/touch", {}]]);
    display.say("power", { brightness: 100, idle: false });
    await expect(page.locator(".veil")).toHaveCSS("opacity", "0");
    await touch("touchEnd");
    await tap(button("Good"));
    await expect.poll(() => done().slice(6)).toEqual([{ do: "made.good", with: { how: "word" } }]);

    // One that did something turns no page when it slides on.
    const long = await at(button("Long"));
    await touch("touchStart", long);
    await expect.poll(() => done().slice(7)).toEqual([{ do: "made.good", with: { how: "long" } }]);
    await touch("touchMove", { ...long, x: long.x - 250 });
    await touch("touchEnd");
    await pause(100);
    expect(turned()).toEqual([]);

    // A finger that swipes over a key, or that the browser takes away, presses nothing.
    const from = await at(button("Good"));
    await touch("touchStart", from);
    for (const x of [30, 60, 90]) await touch("touchMove", { ...from, x: from.x + x });
    await touch("touchEnd");
    await expect.poll(() => turned().length).toBe(0);
    await touch("touchStart", from);
    await touch("touchCancel");
    await expect(down).toHaveCount(0);
    expect(done()).toHaveLength(8);
  } finally {
    await display.remove();
  }
});

test("a double tap counts twice, also while the first command is on its way, and nothing else does", async ({
  page,
}) => {
  const { display, at, button, done, waits, words } = await opened(page);
  const client = await page.context().newCDPSession(page);
  const began = Date.now();
  let lasts = 30;
  /** Taps so many ms after the start by their own clock, however slow this PC is. */
  const taps = async (name, ...times) => {
    const point = await at(button(name));
    for (const time of times) {
      const timestamp = (began + time) / 1000;
      await client.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [point], timestamp });
      await client.send("Input.dispatchTouchEvent", {
        type: "touchEnd",
        touchPoints: [],
        timestamp: timestamp + lasts / 1000,
      });
    }
  };
  /** How many commands these come to when the first has no answer until all were there. */
  const come = async (name, ...times) => {
    const before = done().length;
    const answers = waits();
    await taps(name, ...times);
    await expect.poll(() => done().length).toBe(before + 1);
    await expect(button(name)).toHaveAttribute("data-doing", "running");
    answers();
    await expect(button(name)).not.toHaveAttribute("data-doing", "running");
    await pause(200);
    return done().length - before;
  };
  try {
    expect(await come("Good", 0, 200)).toBe(2);
    // One waits at most, and so long after the first it is impatience.
    expect(await come("Good", 2000, 2400, 2800, 3200)).toBe(2);
    expect(await come("Good", 5000, 5600)).toBe(1);
    // A finger that bounces, and a program that would be there twice.
    expect(await come("Good", 7000, 7050)).toBe(1);
    expect(await come("Open", 9000, 9200)).toBe(1);
    // One that bounces as it is lifted, however long it was down, and one that taps as fast as somebody can.
    lasts = 100;
    expect(await come("Good", 9500, 9620)).toBe(1);
    expect(await come("Good", 10_000, 10_160)).toBe(2);
    lasts = 30;

    // A second finger doesn't take away what says that the first command is running.
    const answers = waits();
    await taps("Good", 11_000);
    await expect(button("Good")).toHaveAttribute("data-doing", "running");
    await taps("Good", 11_300);
    await expect(button("Good")).toHaveAttribute("data-doing", "running");
    answers();
    await expect(button("Good")).not.toHaveAttribute("data-doing", "running");

    // A screen reader clicks without a finger, as often as somebody wants.
    for (let i = 0; i < 2; i++) {
      const sent = done().length;
      await pause(100);
      await button("Good").evaluate((node) => node.click());
      await expect.poll(() => done().length).toBe(sent + 1);
      await expect(button("Good")).not.toHaveAttribute("data-doing", "running");
    }

    // What came to nothing takes the second one with it.
    const before = done().length;
    const says = waits();
    await taps("Bad", 13_000, 13_200);
    says();
    await expect(words).toHaveText("The box said no. Remaining actions skipped.");
    await pause(300);
    expect(done()).toHaveLength(before + 1);
  } finally {
    await display.remove();
  }
});

test("a tap counts when what it is on is drawn again under the finger", async ({ page }) => {
  const { display, touch, at, button, done, down } = await opened(page);
  try {
    await touch("touchStart", await at(button("Good")));
    await expect(down).toHaveCount(1);
    // The same key with other words in it, and everything around it.
    display.set({
      "made.level": 77,
      "made.on": true,
      "made.word": "word",
      "made.rows": [row("Cold", 21), row("Hot", 95)],
    });
    await pause(200);
    await touch("touchEnd");
    await expect.poll(done).toEqual([{ do: "made.good", with: { how: "word" } }]);

    // A card, while the display's brightness, its page's rules and a value on it change.
    await touch("touchStart", await at(page.locator('[data-card="rows"]'), 0.95));
    await expect(down).toHaveCount(1);
    display.say("power", { brightness: 60, idle: false });
    display.set({ "made.rows": [row("Cold", 1), row("Hot", 2), row("New", 3)] });
    await pause(200);
    await touch("touchEnd");
    await expect.poll(() => done().slice(1)).toEqual([{ do: "made.good", with: { how: "card" } }]);
    display.say("power", { brightness: 100, idle: false });

    // A switch that somebody else turns meanwhile.
    const turn = page.getByRole("switch");
    await touch("touchStart", await at(turn));
    await pause(50);
    display.set({ "made.on": false });
    await pause(200);
    await touch("touchEnd");
    await expect.poll(() => done().slice(2)).toEqual([{ do: "made.turn" }]);

    display.show("two");
    const one = page.getByText("Row 1", { exact: true });
    await touch("touchStart", await at(one));
    await expect(down).toHaveCount(1);
    display.set({ "made.many": Array.from({ length: 40 }, (_, i) => row(`Row ${i}`, i + 50)) });
    await pause(200);
    await touch("touchEnd");
    await expect.poll(() => done().length).toBe(4);
  } finally {
    await display.remove();
  }
});

test("what fails after another screen is there is said on the display", async ({ page }) => {
  const grid = { columns: 1, rows: 1 };
  const screen = (title, tap) => ({
    ...{ title, size: { width: 400, height: 240 }, grid, theme: "sidegrid/classic" },
    pages: [{ id: "one", title, cards: [{ id: `of-${title}`, widget: "made/word", at: [0, 0, 1, 1], tap }] }],
  });
  const why = "OBS isn't recording.";
  const display = await madeUpDisplay({
    screen: screen("first", [{ screen: "mine/second" }, { do: "obs.pause", with: { on: true } }]),
    widgets: { "made/word": { title: "Word", view: { text: "Word" } } },
    known: { "made.word": { type: "text" } },
    values: { "made.word": "word" },
    said: async (path, { screen: to }) => {
      // Every touch is told, also before the finger is up. Only the action asks for another screen.
      if (path === "/api/touch" && !to) return [204];
      if (path === "/api/touch") {
        display.put({ screen: screen("second") });
        await expect(page.locator('[data-card="of-second"]')).toBeVisible();
        return [204];
      }
      return [502, { error: { code: "failed", say: why } }];
    },
  });
  await page.goto(display.address);
  await page.locator('[data-card="of-first"]').click({ delay: 300 });
  await expect(page.getByRole("alert")).toHaveText(why);
  await display.remove();
});

test("a pointer that goes up outside the page leaves the swipes after it", async ({ page }) => {
  const { display, touch, turned } = await opened(page, {
    // One that the rail leaves out is reached as any other.
    screen: { ...screen, pages: [screen.pages[1], { ...screen.pages[0], rail: false }] },
  });
  try {
    await page.mouse.move(500, 450);
    await page.mouse.down();
    await page.mouse.move(500, 560);
    await page.mouse.up();
    for (const [by, to] of [
      [-200, "one"],
      [200, "two"],
    ]) {
      await touch("touchStart", { x: 500, y: 480 });
      for (const share of [0.5, 1]) await touch("touchMove", { x: 500 + by * share, y: 480 });
      await touch("touchEnd");
      await expect.poll(() => turned().at(-1)).toBe(to);
      display.show(to);
      await expect(page.locator(`[data-page="${to}"]`)).toHaveCount(1);
    }
  } finally {
    await display.remove();
  }
});

test("a swipe ends with the page it began on, unless a swipe turned it", async ({ page }) => {
  const plain = (id) => ({ id, title: id, cards: [card(`on-${id}`, "many", [0, 0, 2, 2])] });
  const { display, touch, turned } = await opened(page, {
    screen: { ...screen, pages: ["one", "two", "three", "four"].map(plain) },
  });
  const at = (x) => ({ x, y: 480 });
  const isOn = (id) => expect(page.locator(`[data-page="${id}"]`)).toHaveCount(1);
  try {
    // A rule shows another page while the finger is down.
    await touch("touchStart", at(700));
    await touch("touchMove", at(600));
    display.show("two");
    await isOn("two");
    await touch("touchMove", at(400));
    await touch("touchEnd");
    await pause(100);
    expect(turned()).toEqual([]);

    // Two quick swipes: the page of the first one comes when the second one is on its way.
    await touch("touchStart", at(700));
    await touch("touchMove", at(500));
    await touch("touchEnd");
    await expect.poll(turned).toEqual(["three"]);
    await touch("touchStart", at(700));
    display.show("three");
    await isOn("three");
    await touch("touchMove", at(500));
    await touch("touchEnd");
    await expect.poll(turned).toEqual(["three", "four"]);
  } finally {
    await display.remove();
  }
});

test("what a press asks names all it does, and its beginning is on the page", async ({ page }) => {
  const all = [{ do: "made.live" }, { do: "made.twice" }];
  const both = widget({ row: [key("Both", all), key("Scene", { do: "scenes.run", with: { scene: "x" } })] });
  const { display, touch, at, tap, button, done, words } = await opened(page, {
    screen: { ...screen, pages: [{ id: "one", title: "One", cards: [card("both", "both", [0, 0, 2, 2])] }] },
    widgets: { "mine/both": both },
    display: { gestures: { three: { tap: { do: "scenes.run", with: { scene: "x" } } } }, touch: { together: 500 } },
  });
  try {
    await tap(button("Both"));
    await expect(words).toHaveText("Press and hold\nStart the stream?\nTwice?");
    await expect(words).toHaveCount(0);
    await tap(button("Scene"));
    await expect(words).toContainText("Say this first?");
    expect((await words.boundingBox()).y).toBeGreaterThanOrEqual(0);
    // It goes by itself, and the scene wasn't run.
    await expect(words).toHaveCount(0);

    // A gesture has no key to ask on, so it gets one.
    const from = await at(page.locator('[data-card="both"]'), 0.9);
    const points = [0, 1, 2].map((id) => ({ x: from.x + id * 60, y: from.y, id }));
    for (let i = 1; i <= 3; i++) await touch("touchStart", ...points.slice(0, i));
    await touch("touchEnd");
    const asks = page.locator(".panel").getByRole("button", { name: "Run scene" });
    await tap(asks);
    await expect(words).toContainText("Say this first?");
    await tap(asks);
    const run = { do: "scenes.run", with: { scene: "x" } };
    await expect.poll(done).toMatchObject([run, run, { ...run, confirmed: true }]);
    await expect(page.locator(".panel")).toHaveCount(0);
  } finally {
    await display.remove();
  }
});

test("a swipe that begins on what has its own turns no page and presses nothing", async ({ page }) => {
  const press = (id) => key(id, { do: "deck.press", with: { deck: "sidegrid-1", key: id } }, { grow: 1 });
  const go = (how) => ({ do: "made.good", with: { how } });
  const swiped = widget(
    { row: [press("1"), press("2")], swipe: { left: go("on"), right: go("back"), if: "set.swipe" } },
    { settings: [{ type: "switch", id: "swipe", title: "Swipe", default: true }] },
  );
  const cards = [
    card("own", "swiped", [0, 0, 1, 1]),
    card("off", "swiped", [1, 0, 1, 1], { settings: { swipe: false } }),
    card("whole", "many", [0, 1, 1, 1], { swipe: { left: go("card") } }),
  ];
  const { display, touch, at, button, done, down, turned } = await opened(page, {
    screen: { ...screen, pages: [{ id: "one", title: "One", cards }, screen.pages[1]] },
    widgets: { "mine/swiped": swiped, "mine/many": many },
  });
  try {
    const swipe = async (locator, by, ms = 0) => {
      const from = await at(locator);
      await touch("touchStart", from);
      for (const share of [0.3, 0.7, 1]) await touch("touchMove", { ...from, x: from.x + by * share });
      await pause(ms);
      await touch("touchEnd");
    };
    const [own, off] = [button("2").first(), button("1").last()];
    await swipe(own, -150);
    await expect.poll(done).toEqual([go("on")]);
    await swipe(own, 150);
    await expect.poll(done).toEqual([go("on"), go("back")]);
    const plain = page.locator('[data-card="whole"]').getByText("Plain");
    await swipe(plain, -150);
    await expect.poll(() => done().slice(2)).toEqual([go("card")]);
    // It says nothing for this way, and it is still not the display's.
    await swipe(plain, 150);
    await expect(down).toHaveCount(0);
    expect(turned()).toEqual([]);

    // Slowly it does nothing, however far it goes: only a page is turned like that.
    await swipe(plain, 300, 950);
    await swipe(plain, -300, 950);
    await pause(100);
    expect([turned(), done().length]).toEqual([[], 3]);

    // A tap on a key in it is a tap.
    await touch("touchStart", await at(own));
    await touch("touchEnd");
    await expect.poll(() => done().slice(3)).toMatchObject([{ do: "deck.press", finger: "down" }, { finger: "up" }]);

    // Slowly it has to go a quarter of the page.
    await swipe(off, -200, 950);
    await pause(100);
    expect(turned()).toEqual([]);
    await swipe(off, -300, 950);
    await expect.poll(turned).toEqual(["two"]);
    expect(done()).toHaveLength(5);
  } finally {
    await display.remove();
  }
});

test("several fingers do what the display is set to, and press nothing they are on", async ({ page }) => {
  const gestures = {
    two: { up: { page: "two" }, down: { do: "made.bad" } },
    three: {
      tap: { do: "made.held" },
      left: { do: "made.good", with: { how: "{made.word}" } },
      up: { keys: [{ title: "Other", tap: { do: "made.good", with: { how: "other" } } }] },
    },
  };
  const { display, touch, at, tap, button, done, down, words, turned } = await opened(page, {
    // A busy PC sends the fingers of one touch later than a hand does.
    display: { gestures, touch: { together: 500 } },
  });
  try {
    const strip = page.locator(".fault .strip");
    /** So many fingers beside each other that begin on this and go so far, each `after` ms later than the one before. */
    const all = async (count, from, [x, y] = [0, 0], after = 10) => {
      const points = Array.from({ length: count }, (_, i) => ({ x: from.x + i * 60, y: from.y, id: i }));
      for (let i = 1; i <= count; i++) {
        await touch("touchStart", ...points.slice(0, i));
        await pause(after);
      }
      for (const share of x || y ? [0.3, 0.7, 1] : [])
        await touch("touchMove", ...points.map((one) => ({ ...one, x: one.x + x * share, y: one.y + y * share })));
      await touch("touchEnd");
    };
    const good = await at(button("Good"));
    const low = await at(page.locator('[data-card="rows"]'), 0.9);
    await all(3, good, [-150, 0]);
    await expect.poll(done).toEqual([{ do: "made.good", with: { how: "word" } }]);
    await expect(down).toHaveCount(0);
    await all(2, good, [0, 150]);
    await expect(words).toHaveText("The box said no.");
    await all(2, low, [0, -150]);
    await expect.poll(turned).toEqual(["two"]);

    // What has to be held asks for that, in the place of the strip that three fingers show elsewhere.
    await all(3, good);
    await expect(page.locator('.panel [data-part="title"]')).toHaveText("Press and hold");
    await expect(strip).toHaveCount(0);
    expect(done()).toHaveLength(2);
    // While that is asked, nothing else is done.
    await all(3, good, [-150, 0]);
    const held = await at(page.locator(".panel").getByRole("button", { name: "Held" }));
    await touch("touchStart", held);
    await expect.poll(() => done().slice(2)).toEqual([{ do: "made.held", confirmed: true }]);
    await touch("touchEnd");
    await expect(page.locator(".panel")).toHaveCount(0);

    await all(3, low, [0, -150]);
    await tap(button("Other"));
    await expect.poll(() => done().slice(3)).toEqual([{ do: "made.good", with: { how: "other" } }]);
    await expect(page.locator(".panel")).toHaveCount(0);

    // What isn't set does nothing, and neither do two that go up along sliders: those move.
    const fader = await at(page.locator('[data-card="slides"] .fader').first());
    await all(2, fader, [0, -80]);
    await expect
      .poll(() =>
        done()
          .slice(4)
          .map((one) => one.do),
      )
      .toContain("made.set");
    // Its last value goes a little later.
    await pause(500);
    const count = done().length;
    await all(3, good, [150, 0]);
    await all(2, good, [150, 0]);
    await pause(100);
    expect([done().length, turned()]).toEqual([count, ["two"]]);

    // Without anything set it is as ever.
    display.put({ display: { dots: true, touch: { together: 500 } } });
    await expect(page.locator(".stage[data-gestures]")).toHaveCount(0);
    await all(3, good, [-150, 0]);
    await all(2, good, [0, 150]);
    await all(3, good);
    await expect(strip).toContainText("Tap with 3 fingers");
    expect([done().length, turned()]).toEqual([count, ["two"]]);
    await all(2, good, [-150, 0]);
    await expect.poll(turned).toEqual(["two", "two"]);
  } finally {
    await display.remove();
  }
});

test("nothing stays down without a link, and what was pressed then never happens later", async ({ page }) => {
  const { display, touch, at, tap, button, done, down, words } = await opened(page);
  try {
    const fader = page.locator(".fader");
    const [low, high] = [await at(fader, 0.6), await at(fader, 0.3)];
    const deck = await at(button("Deck"));
    await touch("touchStart", { ...deck, id: 1 });
    await expect.poll(done).toMatchObject([{ do: "deck.press", finger: "down", connection: "one" }]);
    await touch("touchStart", { ...deck, id: 1 }, { ...low, id: 2 });
    await touch("touchMove", { ...deck, id: 1 }, { ...high, id: 2 });
    await expect(fader).toHaveAttribute("data-dragged", "");
    display.leave();
    await expect(down).toHaveCount(0);
    await expect(words).toHaveText(["Connection lost. Reconnect and try again.", /onnection (was )?lost/]);
    await expect(page.locator('[role="slider"], .fader input')).toHaveValue("20");
    await touch("touchMove", { ...deck, id: 1 }, { ...low, id: 2 });
    await touch("touchEnd");
    await tap(button("Good"));
    await expect(words.last()).toHaveText("Disconnected. Reconnect before sending.");

    const before = done().length;
    display.back();
    await expect(words).toHaveCount(0);
    await expect(page.locator(".body[data-fitted]")).toHaveCount(3);
    // It answers again: nothing of before comes with it.
    await expect
      .poll(async () => {
        await tap(button("Twice"));
        await pause(100);
        await tap(button("Twice"));
        return done().slice(before);
      })
      .toEqual([{ do: "made.twice", confirmed: true }]);

    // Another page, with a key held.
    await touch("touchStart", await at(button("Deck")));
    await expect.poll(() => done().at(-1).finger).toBe("down");
    display.show("two");
    await expect.poll(() => done().at(-1).finger).toBe("up");
    await expect(down).toHaveCount(0);
    await touch("touchEnd");
  } finally {
    await display.remove();
  }
});

test("a fader follows the finger, not the server, and its last value arrives", async ({ page }) => {
  const { display, touch, at, done, waits, turned } = await opened(page);
  try {
    const [fader, input] = [page.locator(".fader"), page.locator(".fader input")];
    const loud = page.locator('[data-card="slides"] .number [data-part="number"]');
    await expect(loud).toHaveText("-18");
    const [low, high] = [await at(fader, 0.7), await at(fader, 0.2)];
    const began = performance.now();
    await touch("touchStart", low);
    for (let i = 1; i <= 30; i++) await touch("touchMove", { ...low, y: low.y + ((high.y - low.y) * i) / 30 });
    // The browser hands a page its moves once a frame.
    await pause(100);
    const shown = Number(await input.inputValue());
    expect(shown).toBeGreaterThan(60);
    // A number that says how loud it is says meanwhile what is set.
    await expect(loud).toHaveText(String(shown));
    display.set({ "made.level": 5 });
    await pause(200);
    await expect(input).toHaveValue(String(shown));
    await touch("touchEnd");
    await expect.poll(() => done().at(-1)).toEqual({ do: "made.set", with: { of: "one", value: shown } });
    // Ten a second at the most, however long the moves took, with the first and the last.
    expect(done().length).toBeLessThan((performance.now() - began) / 100 + 3);
    await expect(input).toHaveValue(String(shown));
    // Once it is over, the server says what it is.
    await expect(input).toHaveValue("5");
    await expect(loud).toHaveText("-18");

    const toggle = page.getByRole("switch");
    await toggle.click();
    await expect(toggle).toBeChecked();
    await expect.poll(() => done().at(-1)).toEqual({ do: "made.turn" });

    // A bar lies in the way a page is turned.
    const bar = page.locator('[data-card="slides"] .bar');
    const [{ x, width }, middle] = [await bar.boundingBox(), await at(bar)];
    const along = (share) => ({ ...middle, x: x + width * share });
    const drag = async (from, to) => {
      await touch("touchStart", along(from));
      for (let i = 1; i <= 5; i++) await touch("touchMove", along(from + ((to - from) * i) / 5));
      await pause(100);
    };
    const [last, others] = [() => done().at(-1).with?.value, page.locator('[data-card="others"]')];
    await drag(0.95, 0.1);
    await touch("touchEnd");
    await expect.poll(last).toBe(10);
    await pause(100);
    expect(turned()).toEqual([]);

    // The page goes while an answer is waited for: where the finger let go is sent, and where it only was is not.
    for (const isLetGo of [true, false]) {
      const answers = waits();
      await drag(0.2, 0.8);
      if (isLetGo) await touch("touchEnd");
      // What waits is still for whom it was when it was dragged there.
      display.set({ "made.word": "other" });
      display.show("two");
      await expect(others).toHaveCount(1);
      answers();
      if (isLetGo) await expect.poll(() => done().at(-1).with).toEqual({ of: "word", value: 80 });
      else {
        await pause(300);
        expect(last()).not.toBe(80);
        await touch("touchEnd");
      }
      display.set({ "made.word": "word" });
      display.show("one");
      await expect(bar).toBeVisible();
      await expect(page.locator('[data-card="slides"] .body[data-fitted]')).toHaveCount(1);
    }
  } finally {
    await display.remove();
  }
});

test("a rule of a widget opens one item once, and nothing that was so before", async ({ page }) => {
  const { display, tap, done } = await opened(page);
  try {
    const details = page.getByRole("dialog", { name: "Details" });
    const set = (...temps) => display.set({ "made.rows": [row("Cold", temps[0]), row("Hot", temps[1])] });
    set(30, 95);
    await pause(300);
    await expect(details).toHaveCount(0);
    set(85, 95);
    await expect(details).toContainText("About Cold");
    // Its time is over.
    await expect(details).toHaveCount(0);
    set(30, 95);
    await pause(400);
    set(90, 95);
    await pause(600);
    await expect(details).toHaveCount(0);
    await tap(page.locator('[data-card="rows"] [data-part="tile"]').nth(1));
    await expect(details).toContainText("About Hot");
    // They are in the card, and a touch on them isn't one on it.
    await expect(page.locator('[data-card="rows"] .details .body[data-fitted]')).toHaveCount(1);
    await tap(details.getByText("95", { exact: true }));
    await pause(100);
    expect(done()).toEqual([]);
    await tap(details.getByRole("button", { name: "Close" }));
    await expect(details).toHaveCount(0);
  } finally {
    await display.remove();
  }
});

test("what a script builds again under a finger is let go, and never sent for what is there then", async ({ page }) => {
  const how = '{ do: "made.good", with: { how: name } }';
  const deck = '{ do: "deck.press", with: { deck: "sidegrid-1", key: name } }';
  const source = `const word = (w) => w.get("made.word");
    export function view(w) {
      const name = word(w);
      return { col: [
        { row: [{ button: "Deck", tap: ${deck} }, { button: "Sure " + name, tap: { do: "made.twice", with: { how: name } } },
          { button: "Same", tap: { do: "made.twice", with: { how: name } } }] },
        { draw: "one", grow: 1 },
      ] };
    }
    export const draw = { one(g, box, w) {
      const name = word(w);
      return [
        { x: 0, y: 0, w: 200, h: 80, view: { text: "Place" }, tap: ${how}, hold: ${deck} },
        { x: 220, y: 0, w: 200, h: 80, view: { button: "Inner", tap: ${how} } },
      ];
    } };`;
  const act = (id, action) => ({ type: "action", id, title: id, default: { do: action } });
  const scripted = widget(undefined, {
    script: "view.js",
    reads: ["made.word"],
    draws: ["one"],
    settings: [act("good", "made.good"), act("twice", "made.twice"), act("deck", "deck.press")],
  });
  const only = [{ id: "one", title: "One", cards: [card("script", "script", [0, 0, 2, 2])] }];
  const { display, touch, at, tap, button, done, down, words } = await opened(page, {
    screen: { ...screen, pages: only },
    widgets: { "mine/script": scripted },
    scripts: { "mine/script": source },
  });
  try {
    const place = page.locator(".place").first();
    await tap(place);
    await expect.poll(done).toEqual([{ do: "made.good", with: { how: "word" } }]);
    await tap(button("Inner"));
    await expect.poll(done).toHaveLength(2);
    await touch("touchStart", await at(place));
    await expect.poll(() => done().slice(2)).toEqual([{ do: "deck.press", with: { deck: "sidegrid-1", key: "word" } }]);
    await touch("touchEnd");

    // The key of a deck is held, and the script says that this is another key now.
    const same = await button("Deck").elementHandle();
    const press = (key, finger) => ({ do: "deck.press", with: { deck: "sidegrid-1", key }, finger, connection: "one" });
    await touch("touchStart", await at(button("Deck")));
    await expect.poll(() => done().slice(3)).toEqual([press("word", "down")]);
    display.set({ "made.word": "other" });
    await expect.poll(() => done().slice(4)).toEqual([press("word", "up")]);
    await expect(down).toHaveCount(0);
    await touch("touchEnd");
    expect(await same.evaluate((node) => node.isConnected)).toBe(true);

    // A place is another one before the finger goes. Then nothing is sent, neither for this nor for that.
    await touch("touchStart", await at(button("Inner")));
    await expect(down).toHaveCount(1);
    display.set({ "made.word": "third" });
    await expect(down).toHaveCount(0);
    await touch("touchEnd");

    // The second touch was asked for something else.
    await tap(button("Sure third"));
    await expect(words).toHaveText("Tap again to confirm");
    display.set({ "made.word": "fourth" });
    await tap(button("Sure fourth"));
    await expect(words).toHaveText("Tap again to confirm");
    await pause(100);
    expect(done()).toHaveLength(5);
    await tap(button("Sure fourth"));
    await expect.poll(() => done().slice(5)).toEqual([{ do: "made.twice", with: { how: "fourth" }, confirmed: true }]);

    // Also when the key looks the same.
    await tap(button("Same"));
    await expect(words).toHaveText("Tap again to confirm");
    display.set({ "made.word": "fifth" });
    await expect(button("Sure fifth")).toBeVisible();
    await tap(button("Same"));
    await pause(100);
    expect(done()).toHaveLength(6);
    await tap(button("Same"));
    await expect.poll(() => done().slice(6)).toEqual([{ do: "made.twice", with: { how: "fifth" }, confirmed: true }]);
  } finally {
    await display.remove();
  }
});

test("an alert, an ask of an agent and the island are there at once, and both can be answered", async ({ page }) => {
  const said = (template) => ({ template, values: [] });
  const field = { name: "command", text: "npm test" };
  const ask = { id: "a", agent: "Claude Code", tool: "Bash", fields: [field], left: 60_000 };
  const alert = { from: "alert", id: "hot", severity: "danger", text: said("It is hot"), since: 1 };
  const { display, tap, touch, at, button } = await opened(page, {
    screen: { ...screen, island: { close: 2, idle: ["time"] } },
  });
  const sent = (path) => display.sent.filter(([to]) => to === path).map(([, body]) => body);
  const pill = page.locator(".island");
  const [mark, says] = [pill.locator("button.mark"), pill.locator("button.says")];
  /** What moves has come to rest. */
  const still = () => pill.evaluate((node) => Promise.all(node.getAnimations().map((one) => one.finished)));
  try {
    display.say("island", { hidden: false, show: alert });
    await expect(pill).toHaveAttribute("data-mode", "alert");
    // It is said at once that somebody asks, and that opens what is asked.
    display.say("asks", { asks: [ask] });
    await expect(page.locator('.island[data-mode="alert"] button.mark')).toBeVisible();
    await expect(pill).toHaveAttribute("data-mode", "ask");
    await still();

    // Its area is as large as a finger, and the ask's is all the rest.
    const { x, y, width, height } = await mark.boundingBox();
    await touch("touchStart", { x: x + width / 2, y: y + height / 2 + 18 });
    await touch("touchEnd");
    await expect(pill).toHaveAttribute("data-mode", "alert");
    await still();
    await tap(mark);
    await expect(page.locator(".panel")).toBeVisible();
    await touch("touchStart", await at(button("Hold to allow")));
    await expect.poll(() => sent("/api/answer")).toEqual([{ id: "a", answer: "allow", confirmed: true }]);
    await touch("touchEnd");
    await expect(page.locator(".panel")).toHaveCount(0);

    // The same with the keyboard, which stays on the island.
    await expect(pill).toHaveAttribute("data-mode", "ask");
    await mark.focus();
    await page.keyboard.press("Enter");
    await expect(pill).toHaveAttribute("data-mode", "alert");
    await expect(says).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(pill).toHaveAttribute("data-mode", "ask");
    await expect(says).toBeFocused();
    await mark.focus();
    await page.keyboard.press("Enter");
    await expect(says).toBeFocused();
    await page.keyboard.press("Enter");
    await expect.poll(() => sent("/api/seen")).toEqual([{ id: "hot" }]);
  } finally {
    await display.remove();
  }
});

test("a touch on an alert counts when it was meant for it, and an ask is answered beside and on it", async ({
  page,
}) => {
  const said = (template) => ({ template, values: [] });
  const field = { name: "command", text: "npm test" };
  const ask = { id: "a", agent: "Claude Code", tool: "Bash", fields: [field], left: 60_000 };
  const { display, tap, touch, at, button } = await opened(page, { screen: { ...screen, island: { idle: ["time"] } } });
  const sent = (path) => display.sent.filter(([to]) => to === path).map(([, body]) => body);
  const seen = () => sent("/api/seen").map(({ id }) => id);
  const alert = page.locator(".alert:not([data-goes])");
  const come = (id, look, words = "90 degrees") =>
    display.say("alert", {
      lit: [],
      show: {
        ...{ id, alert: id, title: id, severity: "danger", text: said(words), since: 1, test: false },
        look: { style: "card", at: "c", behind: "nothing", size: "M", seconds: 0, ...look },
      },
    });
  const go = async () => {
    display.say("alert", { lit: [] });
    await expect(page.locator(".alert")).toHaveCount(0);
  };
  /** Nothing counts on it any more because it is new. */
  const settled = async (id) => {
    await expect(alert).toContainText(id);
    await pause(700);
  };
  const answered = async (count) => {
    await expect(page.locator(".panel")).toBeVisible();
    await touch("touchStart", await at(button("Hold to allow")));
    await expect.poll(() => sent("/api/answer").length).toBe(count);
    await touch("touchEnd");
    await expect(page.locator(".panel")).toHaveCount(0);
  };
  const middle = { x: 500, y: 250 };
  try {
    // The finger was there before it came.
    await touch("touchStart", middle);
    come("before");
    await settled("before");
    await touch("touchEnd");
    await go();

    // It comes down in the moment in which it comes, however slow this PC is.
    const early = page.evaluate(
      () =>
        new Promise((done) => {
          const look = () => {
            const node = document.querySelector(".host").shadowRoot.querySelector(".alert");
            if (!node) return requestAnimationFrame(look);
            const { x, y } = node.getBoundingClientRect();
            const finger = { clientX: x + 9, clientY: y + 9, pointerId: 7, bubbles: true, composed: true };
            for (const what of ["pointerdown", "pointerup"]) node.dispatchEvent(new PointerEvent(what, finger));
            done();
          };
          look();
        }),
    );
    come("early");
    await early;
    await settled("early");
    expect(seen()).toEqual([]);

    // It has more to say and is larger: what it took just now was the page's.
    const { y, height } = await alert.boundingBox();
    const grown = page.evaluate(
      (bottom) =>
        new Promise((done) => {
          const node = document.querySelector(".host").shadowRoot.querySelector(".alert");
          const look = () => {
            const now = node.getBoundingClientRect();
            if (now.bottom < bottom + 8) return requestAnimationFrame(look);
            const finger = {
              clientX: now.x + 40,
              clientY: now.bottom - 4,
              pointerId: 8,
              bubbles: true,
              composed: true,
            };
            for (const what of ["pointerdown", "pointerup"]) node.dispatchEvent(new PointerEvent(what, finger));
            done();
          };
          look();
        }),
      y + height,
    );
    come("early", {}, "It is at 96 degrees for five minutes now, and the fan at the back is full of dust. ".repeat(4));
    await grown;
    await settled("early");
    expect(seen()).toEqual([]);

    // Anywhere on it. It is said of the one the finger came down on, though another has its place by now.
    await touch("touchStart", await at(alert.locator("strong")));
    come("next");
    await expect(alert).toContainText("next");
    await touch("touchEnd");
    await expect.poll(seen).toEqual(["early"]);

    // Beside a card the island has the ask, and behind one that darkens the page nothing can be touched.
    come("card", { behind: "dim" });
    display.say("asks", { asks: [ask] });
    await settled("card");
    const before = sent("/api/do").length;
    await tap(button("Good"));
    await tap(page.locator(".island button.says"));
    await answered(1);
    await settled("card");
    await tap(alert);
    await expect.poll(seen).toEqual(["early", "card"]);
    expect(sent("/api/do")).toHaveLength(before);

    // All over the page it has the ask itself, and what is asked lies on it.
    display.say("asks", { asks: [{ ...ask, id: "b" }] });
    come("full", { style: "full" });
    await settled("full");
    await tap(alert.locator(".asks"));
    await answered(2);
    await settled("full");
    await touch("touchStart", { x: 60, y: 460 });
    await touch("touchEnd");
    await expect.poll(seen).toEqual(["early", "card", "full"]);
  } finally {
    await display.remove();
  }
});

test("an alert that covers the page ends what fingers do on it, and a swipe on it turns nothing", async ({ page }) => {
  const { display, touch, at, turned } = await opened(page, {});
  const sent = () => display.sent.filter(([to]) => to === "/api/do").length;
  const alert = page.locator(".alert:not([data-goes])");
  const come = (id) =>
    display.say("alert", {
      lit: [],
      show: {
        ...{
          id,
          alert: id,
          title: id,
          severity: "danger",
          text: { template: "Hot", values: [] },
          since: 1,
          test: false,
        },
        look: { style: "full", at: "c", behind: "nothing", size: "M", seconds: 0 },
      },
    });
  const go = async () => {
    display.say("alert", { lit: [] });
    await expect(page.locator(".alert")).toHaveCount(0);
  };
  try {
    // A fader that is dragged stays where it was let go of.
    const fader = await at(page.locator('[data-part="fader"]').first());
    await touch("touchStart", fader);
    await touch("touchMove", { ...fader, y: fader.y - 20 });
    await expect.poll(sent).toBeGreaterThan(0);
    come("drag");
    await expect(alert).toBeVisible();
    await pause(300);
    const before = sent();
    await touch("touchMove", { x: fader.x - 250, y: fader.y });
    await touch("touchEnd");
    await pause(300);
    expect([sent(), turned()]).toEqual([before, []]);
    await go();

    // A finger that was on nothing yet.
    await touch("touchStart", { x: 500, y: 480 });
    come("swipe");
    await expect(alert).toBeVisible();
    await touch("touchMove", { x: 250, y: 480 });
    await touch("touchEnd");
    await pause(100);
    expect(turned()).toEqual([]);
    await go();

    // One that comes down as the alert does.
    const early = page.evaluate(
      () =>
        new Promise((done) => {
          const look = () => {
            const node = document.querySelector(".host").shadowRoot.querySelector(".alert");
            if (!node) return requestAnimationFrame(look);
            const finger = { clientY: 300, pointerId: 7, isPrimary: true, bubbles: true, composed: true };
            node.dispatchEvent(new PointerEvent("pointerdown", { ...finger, clientX: 700 }));
            node.dispatchEvent(new PointerEvent("pointerup", { ...finger, clientX: 400 }));
            done();
          };
          look();
        }),
    );
    come("early");
    await early;
    await pause(100);
    expect(turned()).toEqual([]);
  } finally {
    await display.remove();
  }
});

test("a line shows what the keyboard is on, and never what was touched", async ({ page }) => {
  const { display, tap, touch, at, button } = await opened(page);
  /** How many of all there is have a line because of the focus. */
  const lines = () =>
    page.evaluate(() => {
      // The slider itself is never seen, and has a line beside it.
      const isLined = (one) =>
        one.matches(":focus-visible:not(input)") && getComputedStyle(one).outlineStyle !== "none";
      const isRound = (one) => one.matches(".focus") && getComputedStyle(one).display !== "none";
      const all = [...document.querySelector(".host").shadowRoot.querySelectorAll("*")];
      return all.filter((one) => isLined(one) || isRound(one)).length;
    });
  try {
    const [turn, bar] = [page.locator(".toggle > button"), page.locator(".bar[data-dragging]")];
    for (const one of [button("Good"), turn, bar, page.locator(".fader")]) {
      await tap(one);
      await pause(50);
      expect(await lines()).toBe(0);
    }
    const from = await at(bar);
    await touch("touchStart", from);
    await touch("touchMove", { ...from, x: from.x + 40 });
    await touch("touchEnd");
    expect(await lines()).toBe(0);
    // What opens is gone into only by the keyboard, and what had the focus before has no line when it closes.
    await tap(button("More"));
    await expect(page.locator(".panel")).toHaveCount(1);
    expect(await lines()).toBe(0);
    await tap(button("Close"));
    await expect(page.locator(".panel")).toHaveCount(0);
    expect(await lines()).toBe(0);

    // A key, a switch, a bar and a card that is touched as a whole.
    const seen = new Set();
    for (let i = 0; i < 20; i++) {
      await page.keyboard.press("Tab");
      const on = await page.evaluate(() => {
        const now = document.querySelector(".host").shadowRoot.activeElement;
        return now && (now.dataset.card ?? now.parentElement.classList[0]);
      });
      if (!on) continue;
      seen.add(on);
      expect([on, await lines()]).toEqual([on, 1]);
    }
    expect([...seen]).toEqual(expect.arrayContaining(["row", "toggle", "bar", "fader", "rows"]));
    await tap(button("Good"));
    await pause(50);
    expect(await lines()).toBe(0);
  } finally {
    await display.remove();
  }
});
