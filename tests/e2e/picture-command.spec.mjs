import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { expect, test } from "@playwright/test";
import { programOf } from "../../tools/programs.mjs";

const { env } = process;
const hasEdge = [env["ProgramFiles(x86)"], env.ProgramFiles, env.LOCALAPPDATA].some(
  (folder) => folder && existsSync(join(folder, "Microsoft/Edge/Application/msedge.exe")),
);

const about = { format: 1, about: "For a test." };
const widget = (view) => ({
  ...about,
  title: "One",
  icon: "cpu",
  size: { min: { width: 120, height: 80 }, usual: { width: 240, height: 150 } },
  view,
});
/** Mistakes that the check can't see, each in a part of its own, and a widget without any. */
const FILES = {
  "sidegrid.json": { ...about, title: "Planted", version: "0.1.0", author: "acme", license: "MIT" },
  "widgets/good/widget.json": widget({ col: [{ text: "Load" }, { number: "cpu.load", grow: 1 }] }),
  "widgets/wide/widget.json": widget({
    col: [{ text: "This line of text is much too long for a card that is like this" }],
  }),
  // It has no room for all its rows, and scrolls to them.
  "widgets/scrolls/widget.json": widget({ repeat: "batteries", overflow: "scroll", as: { text: "{item.name}" } }),
  "widgets/squeezed/widget.json": widget({
    col: [
      { number: "cpu.load", size: "XL" },
      { repeat: "batteries", overflow: "scroll", as: { text: "{item.name}" } },
    ],
  }),
  "widgets/web/widget.json": widget({ col: [{ web: "https://example.com", grow: 1 }] }),
  // Its file is no picture, so it never comes, and the others are drawn all the same.
  "widgets/shown/widget.json": {
    ...widget({ col: [{ image: "set.picture", grow: 1 }] }),
    settings: [{ id: "picture", title: "Picture", type: "picture" }],
  },
  "screens/wall/files/gone.png": "nothing",
  "screens/wall/screen.json": {
    ...about,
    title: "Wall",
    size: { width: 300, height: 200 },
    grid: { columns: 1, rows: 1, gap: 8, pad: 8 },
    theme: "sidegrid/classic",
    pages: [
      {
        id: "one",
        title: "One",
        cards: [{ id: "a", widget: "acme.planted/shown", at: [0, 0, 1, 1], settings: { picture: "files/gone.png" } }],
      },
    ],
  },
  "widgets/written/widget.json": { ...widget(), script: "view.js", reads: ["cpu.load"] },
  "widgets/written/view.js":
    'export const view = () => ({ text: "What a script says is also much too long for a card like this" });',
  "themes/bad/theme.json": {
    ...about,
    title: "Bad",
    colors: { screen: "#101418", card: "#1a2027", text: "#f1f4f7", accent: "#4fb3a5" },
    styles: { label: { text: { fill: "text/15" } } },
    effects: { own: [{ name: "Endless", file: "endless.js", layer: "over" }] },
  },
  // Only on the page that a theme is drawn on.
  "themes/bad/effects/endless.js": "export default (fx) => fx.frame(() => { if (fx.size.w === 1520) for (;;); });",
};

/** A plugin with a widget, and a screen of another package that shows it. */
const NEARBY = {
  "sidegrid.json": { ...about, title: "Nearby", version: "0.1.0", author: "acme", license: "MIT" },
  "plugin/plugin.json": {
    ...about,
    title: "Nearby",
    connections: [{ id: "main", title: "Main", address: "https://example.com" }],
    asks: { one: { every: 60, get: { all: "all" } } },
    values: { name: { type: "text", label: "Name" } },
  },
  "plugin/plugin.js": "export const one = ({ all }) => ({ name: all.name });",
  "dev/answer.json": { answers: { all: { name: "The lantern keeper of the northern harbour and all of its lights" } } },
  "widgets/name/widget.json": widget({ col: [{ text: "{this.name}" }] }),
};
const WALL = {
  "sidegrid.json": {
    ...about,
    title: "Wall",
    version: "0.1.0",
    author: "acme",
    license: "MIT",
    needs: { packages: { "acme.nearby": "0.1.0" } },
  },
  "screens/wall/screen.json": {
    ...FILES["screens/wall/screen.json"],
    pages: [{ id: "one", title: "One", cards: [{ id: "a", widget: "acme.nearby/name", at: [0, 0, 1, 1] }] }],
  },
};

// Good test, it found this: the page that pictures are made on was left out of what the browser tests get.
test("a screen is drawn with the widgets of the packages that are given, and what their plugins give for their answers", () => {
  test.skip(!hasEdge, "Microsoft Edge is not on this PC");
  test.setTimeout(600_000);
  const program = programOf("sidegrid-cli");
  const scratch = mkdtempSync(join(tmpdir(), "sidegrid-with-"));
  try {
    for (const [folder, files] of Object.entries({ "acme.nearby": NEARBY, "acme.wall": WALL }))
      for (const [name, file] of Object.entries(files)) {
        mkdirSync(dirname(join(scratch, folder, name)), { recursive: true });
        writeFileSync(join(scratch, folder, name), typeof file === "string" ? file : JSON.stringify(file));
      }
    const draw = (...more) => {
      return spawnSync(program, ["picture", "acme.wall", ...more], { cwd: scratch, encoding: "utf8" }).stdout;
    };
    expect(draw()).toContain("This needs the package acme.nearby");
    const whole = draw("--with", "acme.nearby");
    expect(whole).not.toContain("isn't drawn");
    expect(whole).toContain('"The lantern keeper of the northern harbour and all of its li…" is cut');
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

// Good test, it found this: a picture failed while another program held its file.
test("the command draws a package in Edge, and names the mistakes that are seen on the pictures", () => {
  test.skip(!hasEdge, "Microsoft Edge is not on this PC");
  test.setTimeout(600_000);
  const program = programOf("sidegrid-cli");
  const scratch = mkdtempSync(join(tmpdir(), "sidegrid-command-"));
  try {
    const folder = join(scratch, "acme.planted");
    for (const [name, file] of Object.entries(FILES)) {
      mkdirSync(dirname(join(folder, name)), { recursive: true });
      writeFileSync(join(folder, name), typeof file === "string" ? file : JSON.stringify(file));
    }
    // What it leaves behind would be in here.
    const temp = join(scratch, "temp");
    mkdirSync(temp);
    const options = { cwd: scratch, encoding: "utf8", env: { ...env, TEMP: temp, TMP: temp } };
    const { status, stdout, stderr } = spawnSync(program, ["picture", folder], options);
    expect(stderr).toBe("");
    for (const line of [
      '"This line of text is much too long for a card that is like t…" is cut',
      "hard to read: A label: contrast 1.6",
      '"What a script says is also much too long for a card like thi…" is cut',
      "it never came, and the picture is without it: files/gone.png",
      'Effect "Endless" paused for 5 minutes: it is too slow.',
    ])
      expect(stdout).toContain(line);
    expect(stdout).not.toMatch(/widgets\/good.*Classic/);
    expect(stdout).not.toContain("widgets/scrolls");
    expect(stdout).toMatch(/widgets\/squeezed.*\n.*is hidden/);
    expect(status).toBe(1);
    const pictures = join(scratch, "pictures");
    const drawn = ["good", "scrolls", "shown", "squeezed", "web", "wide", "written"].map(
      (name) => `widget-${name}.png`,
    );
    const all = ["screen-wall.one.png", "theme-bad.png", ...drawn];
    expect(readdirSync(pictures).sort()).toEqual(all);
    for (const name of all) expect(readFileSync(join(pictures, name)).subarray(1, 4).toString()).toBe("PNG");
    // As a report it says the same and fails nothing.
    const asked = ["picture", folder, "--only", "wide", "--in", join(folder, "themes/bad"), "--out", "report"];
    const report = spawnSync(program, asked, options);
    expect([report.stderr, report.status]).toEqual(["", 0]);
    const made = ["list.txt", "widget-wide.bad.png", "widget-wide.classic.png"];
    expect(readdirSync(join(scratch, "report")).sort()).toEqual(made);
    expect(readFileSync(join(scratch, "report/list.txt"), "utf8")).toContain("is cut");
    expect(readdirSync(temp)).toEqual([]);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});
