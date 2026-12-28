import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { button, LONG, range, text } from "../made-up.mjs";

const read = (path) => readFileSync(new URL(`../../../${path}`, import.meta.url));

/** A picture of this size as a PNG: hills under a sky, in other colours for each number. `clear`: without the sky. */
export function hills(width, height, number, clear = false) {
  const hue = (shift) => [0, 1, 2].map((i) => Math.round(120 + 100 * Math.sin(number * 1.7 + shift + i * 2)));
  const [sky, far, near] = [hue(0), hue(1.4), hue(2.8)];
  const rows = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0, at = 0; y < height; y++) {
    at++;
    for (let x = 0; x < width; x++) {
      const line = (y / height) * 3 - 1.6;
      const at2 = Math.sin((x / width) * 5 + number) * 0.4;
      const color = line > at2 + 0.5 ? near : line > -at2 ? far : sky;
      for (const c of color) rows[at++] = Math.round(c * (0.7 + (0.3 * y) / height));
      rows[at++] = clear && color === sky ? 0 : 255;
    }
  }
  const part = (kind, bytes) => {
    const body = Buffer.concat([Buffer.from(kind), bytes]);
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(bytes.length);
    sum.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 6], 8);
  const begin = Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]);
  return Buffer.concat([begin, part("IHDR", head), part("IDAT", deflateSync(rows)), part("IEND", Buffer.alloc(0))]);
}

const day = (n) => new Date(Date.UTC(2026, 0, 31 - (n % 30), 18, 30)).toISOString().replace(".000", "");
const screen = (id, title, pages, everywhere = false, template = false) => ({
  ...{ kind: "screens", id, title, pages, everywhere, template },
});
const picture = (name, n, more) => ({
  ...{ name, kind: "picture", bytes: 310_000 + n * 9_000, width: 1920, height: 1080, changed: day(n) },
  ...{ version: `v${n}`, uses: [], ...more },
});
const used = (...uses) => ({ uses, told: "t" });
const desk = screen("desk", "Desk", ["Main", "Music"]);
const files = [
  picture("evening.png", 1, used(desk, screen("hall", "Hall", [], true))),
  picture("mountains.png", 2, { bytes: 4_200_000, width: 1920, height: 1440 }),
  picture("logo-clear.png", 3, { width: 640, height: 480, ...used(desk) }),
  picture("upright.png", 4, { width: 1080, height: 1920, same: "one" }),
  picture("upright-2.png", 5, { width: 1080, height: 1920, same: "one", bytes: 346_000 }),
  picture(`${LONG.toLowerCase().replaceAll(" ", "-").slice(0, 46)}.png`, 6),
  ...["home", "music", "game"].map((name, i) =>
    picture(`${name}.svg`, 7 + i, { kind: "icon", width: undefined, height: undefined, bytes: 420 }),
  ),
  picture("body.woff2", 10, {
    ...{ kind: "font", width: undefined, height: undefined, bytes: 68_000 },
    ...used({ kind: "changes", id: "sidegrid/classic" }),
  }),
  picture("clouds.mp4", 11, { kind: "video", width: undefined, height: undefined, bytes: 23_400_000 }),
  picture("My notes.txt", 12, {
    ...{ kind: "other", width: undefined, height: undefined, bytes: 1_200 },
    problem:
      "This is nothing the library can have: a picture is PNG, JPEG, WebP or SVG, a video MP4 or WebM, and a font WOFF2.",
  }),
  picture("damaged.png", 13),
];
const at = "mine/files/";
const folder = {
  ...Object.fromEntries(
    files
      .filter(({ kind, name }) => kind === "picture" && name !== "damaged.png")
      .map(({ name, width, height }, n) => [
        at + name,
        hills(Math.round(width / 4), Math.round(height / 4), n, name.includes("clear")),
      ]),
  ),
  ...Object.fromEntries(
    ["home", "music", "game"].map((name) => [`${at}${name}.svg`, read(`builtin/icons/${name}.svg`)]),
  ),
  [`${at}body.woff2`]: read("web/ui/fonts/geist.woff2"),
  [`${at}damaged.png`]: hills(64, 64, 1).subarray(0, 90),
};
const many = range(500).map((n) => picture(files[n % 6].name, n, { ...files[n % 6], name: `photo-${n}.png` }));
const manyFiles = Object.fromEntries(range(500).map((n) => [`${at}photo-${n}.png`, hills(320, 180, n)]));
const tags = {
  format: 1,
  files: [
    { id: "evening.png", tags: ["holiday", "warm"] },
    { id: "mountains.png", tags: ["holiday"] },
    { id: "logo-clear.png", tags: ["work", LONG.slice(0, 40)] },
  ],
};
const answers = (list, unsure = []) => ({
  "/api/library": { files: list, unsure },
  "/api/files/library": tags,
});
const usual = answers(files);

/** Every picture that can be seen is there, or is known to be broken. */
const drawn = (p) =>
  p.waitForFunction(() =>
    [...document.querySelectorAll("li[data-name]")].every((tile) => {
      const { top, bottom } = tile.getBoundingClientRect();
      const box = tile.querySelector("button > span");
      const image = box.querySelector("img");
      return (
        bottom < 0 || top > innerHeight || (image ? image.complete && image.naturalWidth > 0 : box.children.length)
      );
    }),
  );
const until = (p) => p.locator("li[data-name]");
/** Puts files into the server's folder before it starts. */
export const lay = (what) => (folder) => {
  for (const [path, bytes] of Object.entries(what)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), bytes);
  }
};
const usually = { before: lay(folder), answers: usual, until, open: drawn };
const choose =
  (...names) =>
  async (p) => {
    for (const name of names) {
      const tile = p.locator(`li[data-name="${name}"]`);
      await tile.scrollIntoViewIfNeeded();
      await tile.getByRole("button").click({ modifiers: names.length > 1 ? ["Control"] : [] });
    }
  };
const own = {
  format: 1,
  title: "Desk",
  size: { width: 1920, height: 550 },
  grid: { columns: 12, rows: 6, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  template: true,
  pages: [{ id: "main", title: "Main", cards: [{ id: "clock", widget: "sidegrid/clock", at: [0, 0, 6, 6] }] }],
};
const neon = {
  format: 1,
  title: "Neon",
  colors: { screen: "#101418", card: "#1a2027", text: "#f1f4f7", accent: "#4fb3a5" },
};
/** Presses the one with this name, and then Delete. */
const deleteOwn = (title) => async (p) => {
  await p.locator("main").getByRole("button", { name: title }).first().click();
  await button(p, "Delete").click();
};
/** It isn't deleted for real: the others are to see it. */
const kept = (kind) => (p) =>
  p.route(`**/api/files/${kind}/*`, (route) =>
    route.request().method() === "DELETE" ? route.fulfill({ status: 204 }) : route.fallback(),
  );
const things = {
  "themes/library-neon": neon,
  "changes/mine%2Flibrary-neon": { format: 1, theme: "mine/library-neon", colors: { "": { accent: "#ff8800" } } },
  "screens/library-hall": { ...own, title: "Hall", theme: "mine/library-neon", template: undefined },
  "screens/library-one": own,
  "screens/library-two": { ...own, title: LONG.slice(0, 60) },
};
const things_ = { answers: usual, until: (p) => p.locator("main .stage") };

export const states = [
  { name: "none", answers: answers([]), until: text("Your library is empty") },
  { name: "usual", ...usually },
  { name: "chosen", ...usually, act: choose("evening.png") },
  { name: "several", ...usually, act: choose("evening.png", "mountains.png", "home.svg") },
  { name: "problem", ...usually, act: choose("My notes.txt") },
  { name: "font", ...usually, act: choose("body.woff2") },
  { name: "same", at: "library/same", ...usually, act: choose("upright.png") },
  { name: "unused", at: "library/unused", ...usually },
  { name: "tag", at: "library/tag/holiday", ...usually },
  {
    name: "not-found",
    ...usually,
    act: (p) => p.getByLabel("Search the library").fill("nothing"),
    until,
    open: undefined,
  },
  { name: "much", before: lay(manyFiles), answers: answers(many), until, open: drawn },
  {
    name: "delete",
    ...usually,
    answers: answers(files, [{ kind: "widgets", id: "gauge" }]),
    async act(p) {
      await choose("evening.png", "logo-clear.png", "mountains.png")(p);
      await button(p, "Delete 3 files").click();
    },
  },
  {
    name: "deleted",
    ...usually,
    async act(p) {
      let went = false;
      await p.route("**/api/library/*", (route) => {
        if (route.request().method() !== "DELETE") return route.fallback();
        went = true;
        return route.fulfill({ status: 204 });
      });
      // A file that is still listed counts as brought back, and nothing is said of it then.
      await p.route("**/api/library", async (route) => {
        if (!went) return route.fallback();
        // Node knows no .localhost name.
        const answer = await route.fetch({ url: route.request().url().replace("studio.localhost", "127.0.0.1") });
        const all = await answer.json();
        const files = all.files.filter(({ name }) => name !== "mountains.png");
        return route.fulfill({ response: answer, json: { ...all, files } });
      });
      await choose("mountains.png")(p);
      await button(p, "Delete").click();
      await button(p, "Undo").waitFor();
    },
  },
  {
    name: "refused",
    ...usually,
    async act(p) {
      const file = (name, buffer) => ({ name, mimeType: "", buffer: Buffer.from(buffer) });
      const all = [file("IMG_0042.HEIC", "\0\0\0\x18ftypheic\0\0\0\0"), file(`${LONG}.docx`, "PK")];
      // The list is made up. What is sent is answered by the server.
      await p.route(
        (url) => url.pathname === "/api/library",
        (route) => (route.request().method() === "POST" ? route.continue() : route.fallback()),
      );
      await p.getByLabel("Files to add").setInputFiles(all);
      await text("2 files weren't added:")(p).waitFor();
    },
  },
  {
    name: "drop",
    ...usually,
    async act(p) {
      await p.getByRole("button", { name: "Add files", disabled: false }).waitFor();
      await p.evaluate(() => {
        const dataTransfer = new DataTransfer();
        dataTransfer.items.add(new File(["a"], "a.png"));
        window.dispatchEvent(new DragEvent("dragover", { dataTransfer, cancelable: true }));
      });
    },
  },
  { name: "templates", at: "library/templates", ...things_, files: things },
  { name: "widgets-none", at: "library/widgets", answers: usual, until: text("No widgets yet") },
  { name: "themes", at: "library/themes", ...things_ },
  { name: "themes-delete", at: "library/themes", ...things_, act: deleteOwn(/^Neon/) },
  {
    ...{ name: "themes-deleted", at: "library/themes", ...things_ },
    async act(p) {
      await kept("themes")(p);
      await deleteOwn(/^Neon/)(p);
      await p.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
      await button(p, "Undo delete · Neon").waitFor();
    },
  },
  {
    ...{ name: "templates-deleted", at: "library/templates", ...things_ },
    async act(p) {
      await kept("screens")(p);
      await deleteOwn(/^Desk/)(p);
      await button(p, "Undo delete · Desk").waitFor();
    },
  },
  { name: "gone", answers: { "/api/library": "gone" }, until: text("The library can't be read") },
];
