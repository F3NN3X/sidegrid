// Writes the format pages (docs/formats/) and the guides `sidegrid new` hands out from schemas/, builtin/ and the
// hand-written guides. All of it is generated and never edited, apart from docs/formats/guide-*.md.
//   node tools/docs.mjs          writes them
//   node tools/docs.mjs --check  writes nothing, exits 1 when one is out of date
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, posix, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const schemasDir = join(root, "schemas");
const DOCS = "docs/formats";
const GUIDES = "crates/sidegrid-formats/src/generated/guides";
const BANNER = "<!-- Generated from schemas/ by tools/docs.mjs. Generated, never edited. -->";
const MAX_GUIDE = 84000;
const BIG_ENUM = 6;
// Choices between plain things that are explained once, in the index, instead of at every field.
const EXPLAINED = ["tunable", "corner", "any-icon", "minutes", "switch-or-name"];

const read = (file) => readFileSync(join(root, file), "utf8").replaceAll("\r\n", "\n");
const byName = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const json = (value) => JSON.stringify(value, null, 2);

/** JSON for reading: what fits on one line stays on one. */
function pretty(value, indent = "") {
  const flat = Array.isArray(value)
    ? `[${value.map((v) => pretty(v)).join(", ")}]`
    : value && typeof value === "object"
      ? Object.keys(value).length
        ? `{ ${Object.entries(value)
            .map(([k, v]) => `${JSON.stringify(k)}: ${pretty(v)}`)
            .join(", ")} }`
        : "{}"
      : JSON.stringify(value);
  if (flat.length + indent.length <= 90 || typeof value !== "object" || value === null) return flat;
  const inner = `${indent}  `;
  return Array.isArray(value)
    ? `[\n${value.map((v) => `${inner}${pretty(v, inner)}`).join(",\n")}\n${indent}]`
    : `{\n${Object.entries(value)
        .map(([k, v]) => `${inner}${JSON.stringify(k)}: ${pretty(v, inner)}`)
        .join(",\n")}\n${indent}}`;
}

// ---- the schemas

function schemaFiles(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .sort((a, b) => byName(a.name, b.name))
    .flatMap((e) =>
      e.isDirectory()
        ? schemaFiles(join(dir, e.name))
        : e.name.endsWith(".schema.json")
          ? [
              relative(schemasDir, join(dir, e.name))
                .replaceAll("\\", "/")
                .replace(/\.schema\.json$/, ""),
            ]
          : [],
    );
}

// What goes between the server and its pages is nobody else's to write.
const keys = schemaFiles(schemasDir).filter((k) => !k.startsWith("wire/"));
const schemas = Object.fromEntries(
  keys.map((k) => [k, JSON.parse(readFileSync(join(schemasDir, `${k}.schema.json`), "utf8"))]),
);

/** Follows $ref until a node that is not one. Returns the node and the file it lies in. */
function deref(node, key) {
  let current = { node, key };
  while (current.node.$ref) {
    const ref = current.node.$ref;
    current = ref.startsWith("#/$defs/")
      ? { node: schemas[current.key].$defs[ref.slice(8)], key: current.key }
      : {
          node: schemas[posix.normalize(posix.join(posix.dirname(current.key), ref)).replace(/\.schema\.json$/, "")],
          key: posix.normalize(posix.join(posix.dirname(current.key), ref)).replace(/\.schema\.json$/, ""),
        };
  }
  return current;
}

/** True for what has fields of its own, or is a choice between such things. */
function structural(node, key) {
  const d = deref(node, key);
  if (d.node.properties || d.node.allOf) return true;
  if (d.node.type === "object" && d.node.title && typeof d.node.additionalProperties === "object") return true;
  return (d.node.anyOf ?? d.node.oneOf ?? []).some((alt) => structural(alt, d.key));
}

/** Text types and long lists of words get a place of their own, so they are said once. */
function named(node, key) {
  if (EXPLAINED.includes(key)) return true;
  if (node.properties || node.anyOf || node.oneOf || node.allOf) return false;
  return (node.type === "string" && !node.enum) || (node.enum?.length ?? 0) > BIG_ENUM;
}

// ---- the sections: every file that is more than a word, and every titled object inside one

const sections = new Map();
const slugOf = (title) => title.toLowerCase().replace(/[^a-z0-9]+/g, "-");

for (const key of keys) {
  const node = schemas[key];
  if (structural(node, key) || named(node, key)) {
    sections.set(key, { id: key, key, node, title: node.title, named: !structural(node, key), deps: [] });
  }
}

function findInline(node, key, top) {
  if (Array.isArray(node)) {
    for (const n of node) findInline(n, key, false);
    return;
  }
  if (node === null || typeof node !== "object") return;
  if (!top && node.title && typeof node.title === "string" && structural(node, key)) {
    const id = `~${node.title}`;
    const have = sections.get(id);
    if (have && json(have.node) !== json(node)) throw new Error(`${node.title} is two different things`);
    if (!have) sections.set(id, { id, key, node, title: node.title, named: false, deps: [] });
  }
  for (const [k, v] of Object.entries(node))
    if (k !== "enum" && k !== "const" && k !== "default") findInline(v, key, false);
}
for (const key of keys) findInline(schemas[key], key, true);

// A titled object inside a file may share its name with a file of its own; it then takes its owner's name in front.
const anchors = new Map();
for (const s of [...sections.values()].sort((a, b) => Number(a.id.startsWith("~")) - Number(b.id.startsWith("~")))) {
  if (anchors.has(slugOf(s.title)) && s.id.startsWith("~")) s.title = `${schemas[s.key].title} ${s.title}`;
  const slug = slugOf(s.title);
  if (anchors.has(slug)) throw new Error(`${s.title} and ${anchors.get(slug)} would share the link #${slug}`);
  anchors.set(slug, s.title);
}

/** The sections a node mentions, in the order it does. */
function mentions(node, key, out, top) {
  if (Array.isArray(node)) {
    for (const n of node) mentions(n, key, out, false);
    return;
  }
  if (node === null || typeof node !== "object") return;
  if (node.$ref) {
    if (node.$ref.startsWith("#/$defs/")) return mentions(deref(node, key).node, key, out, false);
    const target = deref(node, key);
    const own = [...sections.values()].find(
      (s) => s.key === target.key && !s.id.startsWith("~") && s.node === target.node,
    );
    if (own) out.add(own.id);
    return;
  }
  if (!top && node.title && sections.has(`~${node.title}`) && structural(node, key)) {
    out.add(`~${node.title}`);
    return;
  }
  for (const [k, v] of Object.entries(node))
    if (k !== "enum" && k !== "const" && k !== "default" && k !== "$defs") mentions(v, key, out, false);
}
for (const s of sections.values()) {
  const out = new Set();
  mentions(s.node, s.key, out, true);
  out.delete(s.id);
  s.deps = [...out];
}

// ---- the pages

const PAGES = [
  {
    file: "package",
    blurb: "Who made a package and what it needs",
    title: "The package file",
    intro:
      "`sidegrid.json` says who made a package and what it needs; the rest of a package is found by where it lies in its folder, which is named `publisher.name`.",
    roots: ["package", "part-name"],
    after: [
      "```text",
      "f3nn3x.proxmox/",
      "  sidegrid.json               this page",
      "  plugin/plugin.json          [plugin](plugin.md), with plugin.js beside it",
      "  widgets/<name>/widget.json  [widgets](widget.md), one folder each",
      "  themes/<name>/theme.json    [themes](theme.md), with drawings/, effects/, fonts/ and images/",
      "  screens/<name>/screen.json  [ready-made screens](screen.md)",
      "  dev/answer.json             saved answers to try a plugin on, never packed (see [Answer](plugin.md#answer))",
      "```",
    ],
    example: { file: "crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/sidegrid.json" },
    extra: [
      "## Sharing it",
      "",
      "A plugin and a script run when Themely has signed the package, or when whoever installs it says so: a plugin only from its folder, and a script also from a file, by pressing and holding. Only Themely signs.",
      "",
      "A file that Sidegrid's **Export** made is a zip with one folder, named `shared.` and a name of its own. `shared` is no publisher. **File › Send to Themely…** in Sidegrid makes one under your name of a widget or a theme, and sends it. By hand:",
      "",
      "1. Unpack it, and name the folder `yourname.name`, in small letters, digits and dashes.",
      "2. Its files name each other with the old name, such as `shared.desk-1a2b3c4d/widget-1`. Put the new name in each of those places. The folders of the widgets and themes can be named anew too, together with what names them.",
      "3. In `sidegrid.json`, write `about`, `author`, `license` (the export says `All rights reserved`), `version`, and in `credits` each font and picture made by others, with its licence.",
      "4. Run `sidegrid check <folder> --strict`, then `sidegrid picture <folder>` and look at every picture, then `sidegrid pack <folder>`.",
      "",
      "`sidegrid pack <folder>` writes the package as one file, `<id>-<version>.sidegrid`. It refuses a package with errors, and leaves out `dev/`, hidden files and everything the format has no place for.",
      "",
      "To share a package on Themely, keep it small: at most 8 MB as a file, 256 files, and 4 MB for each of them. Sidegrid itself opens a package of up to 64 MB unpacked, with 2,000 files.",
      "",
      "Themely reads the package with the same checker, but runs nothing of it: no plugin's script, no effect. `sidegrid check <file> --read` shows what it is told, and `--json` gives it as Themely gets it:",
      "",
      "| Field | What it is |",
      "| --- | --- |",
      "| `checksVersion` | A number that rises when the checks change. |",
      "| `id`, `title`, `version`, `needs` | From the folder's name and `sidegrid.json`. |",
      "| `kinds` | What lies in it: `plugin`, `widgets`, `themes`, `screens`. |",
      "| `moves` | Whether a theme in it has something that moves, and may flash. |",
      "| `may` | What it may do, each with an `id`, a `title` and a `detail`. It is `null` when there are errors. |",
      "| `digest` | A number for the unpacked folder. It is another one when any file in it is. |",
      "| `notRun` | The scripts in it. None of them was run. |",
      "| `findings` | What is wrong, each with `level`, `rule`, `file`, `at`, `problem` and `fix`. |",
      "",
      "When the PC could not look, for a full drive or a missing folder, that says nothing of the package. The command then exits 2, and the JSON has only `checksVersion` and `couldNotLook`, which says why.",
      "",
      "What could not be read is `null`. A script that breaks is not found this way, so run `sidegrid check <folder> --strict` and `sidegrid picture <folder>` yourself first: those do run it, shut in.",
      "",
    ],
  },
  {
    file: "plugin",
    blurb: "What a plugin asks for and which values it brings",
    title: "The plugin file",
    intro:
      "`plugin/plugin.json` says what a plugin asks for and which values it brings, so what it may do can be read without running it.",
    roots: [
      "plugin",
      "connection",
      "connection-field",
      "ask",
      "request",
      "snmp-value",
      "snmp-column",
      "live",
      "live-match",
      "auth",
      "plugin-command",
      "answer",
    ],
    example: {
      file: "crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.everything/plugin/plugin.json",
      cut: (p) => ({
        format: p.format,
        connections: [p.connections[1]],
        asks: { account: p.asks.account },
        values: { "account.name": p.values["account.name"], cpu: p.values.cpu },
        commands: { refresh: p.commands.refresh },
      }),
      note: "A plugin with one connection that asks for a token, one ask, two values and a command.",
    },
  },
  {
    file: "values",
    blurb: "What a value is, and the values Sidegrid brings",
    title: "Values",
    intro:
      "A value is one thing that is known, such as the load of the processor; a plugin or Sidegrid itself brings it and a widget shows it.",
    roots: ["value", "source", "command", "unit", "levels"],
    values: true,
    extra: [
      "## Reading a value by name",
      "",
      "A widget reads a value by its name. Where the name starts says where the value comes from:",
      "",
      "| Name | Is |",
      "| --- | --- |",
      "| `cpu.load`, `now` | A value of Sidegrid's own, from the list at the end of this page |",
      "| `this.cpu` | A value of the plugin in the widget's own package, from the connection the card was given. A widget with a `source` reads that source's values this way too |",
      "| `set.hot` | A setting of the widget, by its id |",
      "| `set.game.auto` | For a choice with an Auto that is a row of a list: whether it is on Auto now, also because the chosen row is gone |",
      "| `set.at.ago` | For a setting that is a date and a time: the seconds since then, below 0 as long as it is still to come |",
      "| `my.open` | The widget's own memory, from `my` in widget.json |",
      "| `item.name` | A field of the item being drawn, inside `repeat` and `table` |",
      "| `this.drives.disk-1.temp` | One field of one item of a list, by the item's key |",
      "| `this.games.{set.league}` | A name with a part filled in from another value |",
      "",
      'In a text, a value stands in braces: `"{this.name}"`. After a colon comes how it is written, with one of the words of [ValueFormat](README.md#valueformat) such as `{item.at:ago}` or `{cpu.temp:1}`; `{set.value:label}` is the name people see for a value or for the option that is chosen, `{this.drives:count}` is how many items a list has, and `{media.position:left}` is what a number still has to its top. A time with `:seconds` always has its seconds, and one with `:clock` never. A name in braces is only read in a text; an element that shows a value takes the bare name.',
      "",
    ],
    example: {
      file: "builtin/sources/media/source.json",
      cut: (s) => ({
        format: s.format,
        title: s.title,
        values: { "media.title": s.values["media.title"], "media.position": s.values["media.position"] },
        commands: { "media.seek": s.commands["media.seek"] },
      }),
      note: "A source with two values and a command.",
    },
  },
  {
    file: "conditions-and-actions",
    blurb: "When something holds, and what a touch does",
    title: "Conditions and actions",
    intro: "A condition says when something holds, and an action says what a touch or a rule does.",
    roots: ["condition", "action", "actions"],
    example: {
      file: "builtin/widgets/now-playing/widget.json",
      cut: (w) => ({ row: findDeep(w, (n) => n.row?.[0]?.button !== undefined).row.slice(0, 3) }),
      note: "Three keys of the widget `now-playing`. The first does a command when it is touched. The other two take turns: one shows while the music plays, the other while it does not.",
      second: {
        file: "builtin/widgets/deck/widget.json",
        at: "view.col.0.as.tap",
        note: "A command with what it needs to know, from the widget `deck`:",
        second: {
          file: "builtin/widgets/value/widget.json",
          at: "settings.4.if",
          note: "A condition that compares: this setting shows while the setting `style` is `gauge`. From the widget `value`:",
        },
      },
    },
  },
  {
    file: "widget",
    blurb: "Which values a widget shows and how they belong together",
    title: "The widget file",
    intro:
      "`widgets/<name>/widget.json` says which values to show and how they belong together, with no colours and no sizes in pixels. A widget has exactly one of `view` (what it shows, written as elements) and `script` (a `view.js` that gives the whole view).",
    roots: ["widget", "setting", "list-field"],
    example: { file: "builtin/widgets/fans/widget.json" },
  },
  {
    file: "elements",
    blurb: "The building blocks of a widget's view",
    title: "Elements",
    intro:
      "A widget's `view` is one element, and elements that hold others (`col`, `row`, `repeat`, `table`) build it up; the first word of an element says which it is.",
    roots: [
      "element",
      "element-common",
      "element-size",
      "element-state",
      "element-box",
      "element-list",
      "element-reading",
      "element-format",
      "element-touch",
      "element-command",
      "column",
      "value-change",
      ...keys.filter((k) => k.startsWith("elements/")),
    ],
    example: {
      file: "builtin/widgets/glance/widget.json",
      at: "view",
      cut: (v) => ({ row: v.row.slice(0, 2), gap: v.gap }),
      note: "Two of the tiles in a row of the widget `glance`.",
    },
  },
  {
    file: "theme",
    drawings: true,
    blurb: "How everything looks",
    title: "The theme file",
    intro:
      "`themes/<name>/theme.json` says how everything looks; only four colours are needed (`screen`, `card`, `text` and `accent`), and what is left out comes from Classic. Wherever a field takes a number, it may take `{option}` instead: the name of one of the theme's options, in braces, so the person who uses the theme chooses the number.",
    roots: ["theme", "colors", "box", "text-style", "style", "part"],
    extra: [
      "## Finer points, by example",
      "",
      "What these fields are is said below. Each piece stands where its first names say.",
      "",
      "A line round a box, the line of a graph and the bars of a spectrum take a gradient as well as a colour. In a graph it runs over the whole of it, and what is under the line has it too. It holds for the first line: a second one keeps its colour, so that the two can be told apart.",
      "",
      "```json",
      '{ "styles": { "card": { "box": { "line": { "color": { "gradient": ["accent", "my-pink"], "angle": 135 }, "width": 2 } } } },',
      '  "elements": { "trend": { "color": { "gradient": ["accent", "my-pink"], "angle": 90 } },',
      '                "spectrum": { "color": { "gradient": ["accent", "my-pink"], "angle": 90 } } } }',
      "```",
      "",
      "Bars at half the usual thickness. A gradient that fills a bar from its start to its end does so in an upright one too, from the foot up.",
      "",
      "```json",
      '{ "elements": { "bar": { "thick": 0.5 } }, "styles": { "bar-fill": { "box": { "fill": { "gradient": ["accent", "my-pink"], "angle": 90 } } } } }',
      "```",
      "",
      "A bar that goes from green to red over all of its length, so that half full is green and yellow. Without `reveal` the fill moves along with the value, and its end colour is seen however full the bar is. It holds for bars that stand, bars of blocks or cells, ranges, and meters of sound. Give a palette that wants one colour the same for all three:",
      "",
      "```json",
      '{ "elements": { "bar": { "reveal": true } },',
      '  "styles": { "bar-fill": { "box": { "fill": { "gradient": ["ok", "warning", "danger"], "angle": 90 } } } } }',
      "```",
      "",
      "A block of a timeline, and the line at the time it is now:",
      "",
      "```json",
      '{ "styles": { "block": { "box": { "fill": "accent/20", "corners": "round 4" } }, "now": { "box": { "fill": "my-pink" } } } }',
      "```",
      "",
      "A drawing that covers a box and is cut off at the top, so that its hills stay on the ground:",
      "",
      "```json",
      '{ "styles": { "card": { "box": { "fill": [{ "drawing": "hills", "size": "cover", "at": "b" }, "card"] } } } }',
      "```",
      "",
      "Two ornaments: a sun that is cut off by the card's round corner, and lights that stay on a small card, where an ornament otherwise goes when the text reaches it.",
      "",
      "```json",
      '{ "styles": { "card": { "box": { "decor": [',
      '  { "name": "sun", "at": "br", "x": -20, "y": -20, "w": 60, "h": 60, "fill": "accent", "corners": "round 50%", "clip": true },',
      '  { "name": "lights", "at": "t", "w": "100%", "h": 18, "drawing": "lights", "keep": true }',
      "] } } } }",
      "```",
      "",
      "An option that only palettes set. The user is not shown it:",
      "",
      "```json",
      '{ "options": [{ "id": "season", "title": "Season", "default": "summer", "hidden": true,',
      '    "choices": [{ "value": "summer", "title": "Summer" }, { "value": "winter", "title": "Winter" }] }],',
      '  "palettes": [{ "id": "winter", "title": "Winter", "values": { "season": "winter" } }] }',
      "```",
      "",
      "An icon of a theme's own (`icons/<name>.svg`) is drawn in the colour of the text beside it, whatever colour its file says, and has no gradients. `fill`, `opacity` and what `stroke` is, its ends and corners too, count on its `<svg>` as well. A `stroke-width` there does not: how thick the lines of all icons are is `width` under `icons`. What has a `fill` and no `stroke` of its own, there or on its `<svg>`, gets no line round it.",
      "",
      "## What moves in a drawing",
      "",
      'A `<g>` or a shape in `drawings/<name>.svg` moves by itself with `data-loop="<how> <seconds>"`, where the seconds are what one round takes, 1 to 600. A third number says how many seconds it is ahead of the others, so that they take turns. With calm effects, or none, all of them stand still. It moves where it is drawn by itself: as the `drawing` of an ornament, behind the page, or as an element such as a gauge. As a `fill` it is a picture, and stands still.',
      "",
      "- `blink`: on, then low, in one step. It costs almost nothing, however many cards have it, so it is the one for lights on every card. The seconds ahead are taken in steps of 0.2 and a round in steps of 0.4, so that many change at once, and on a page at most 200 blink: any more stay on. A drawing with three groups that take turns:",
      "",
      "```xml",
      '<svg viewBox="0 0 96 18" preserveAspectRatio="xMinYMin slice">',
      '  <g data-loop="blink 2.4"><circle cx="16" cy="9" r="5" fill="danger"/></g>',
      '  <g data-loop="blink 2.4 0.8"><circle cx="48" cy="9" r="5" fill="ok"/></g>',
      '  <g data-loop="blink 2.4 1.6"><circle cx="80" cy="9" r="5" fill="accent"/></g>',
      "</svg>",
      "```",
      "",
      "- `fall`: down through the whole drawing, and in again from above. Draw what falls once, spread over the height of the `viewBox`. It is one layer that the browser moves, so use one or two, behind the cards:",
      "",
      "```xml",
      '<svg viewBox="0 0 1600 900" preserveAspectRatio="xMidYMax slice">',
      '  <g data-loop="fall 40" fill="text/60"><circle cx="300" cy="120" r="4"/><circle cx="900" cy="480" r="5"/><circle cx="1400" cy="760" r="4"/></g>',
      '  <path d="M0 850C400 800 1100 890 1600 838V900H0Z" fill="text/20"/>',
      "</svg>",
      "```",
      "",
      "- `spin`, `sway`, `bob`, `drift`, `pulse`, `breathe` and `stream` move without a stop. Each is a layer of its own that costs a little all the time: keep them to the page and to a gauge, and off what every card has.",
      "",
      "A drawing whose shape is not that of its box is cut or stretched as its own `preserveAspectRatio` says: with `xMidYMax slice` it covers the box and what is at the bottom stays.",
      "",
    ],
    example: {
      file: "builtin/themes/classic/theme.json",
      cut: (t) => ({
        format: t.format,
        title: t.title,
        about: t.about,
        colors: t.colors,
        styles: Object.fromEntries(Object.entries(t.styles).slice(0, 2)),
      }),
      note: "The colours of Classic and two of its styles.",
    },
  },
  {
    file: "screen",
    widgets: true,
    blurb: "Pages of widgets made for one shape of display",
    title: "The screen file",
    intro:
      "`screens/<name>/screen.json` is a set of pages made for one shape of display, with the widgets on each page and the rules for when a page shows itself.",
    roots: ["screen", "page", "card", "rule", "pinned", "island", "theme-choice", "background"],
    example: { file: "builtin/screens/starter/screen.json" },
  },
  {
    file: "alerts",
    blurb: "What calls for attention when it happens",
    title: "Alerts",
    intro:
      "`state/alerts.json` in the data folder holds every alert, which is something that calls for attention when it happens, and how alerts are shown; check it with `sidegrid check <data folder>`. An alert has exactly one of `when` (a value) and `notice` (a Windows notification). `until` goes only with `when`. `changes` in a condition is for alerts and the island's rules, nowhere else. Quiet hours are written `HH:MM`, and may end the next morning.",
    roots: ["alerts", "alert", "alert-look"],
    example: {
      text: {
        format: 1,
        look: { style: "auto", seconds: 8 },
        quiet: { from: "22:00", to: "07:00", severity: "danger" },
        alerts: [
          {
            id: "pc-hot",
            title: "The processor is hot",
            when: { value: "cpu.temp", above: 90 },
            severity: "danger",
            for: 10,
            again: 300,
            text: "The processor has been over 90 for a while: {alert.value}.",
          },
        ],
      },
      note: "An alert that shows when the processor has been over 90 degrees for ten seconds, and may come back after five minutes. Written for this page: the repository holds no alerts file.",
    },
  },
  {
    file: "scenes",
    blurb: "Several actions with one name",
    title: "Scenes",
    intro:
      "`state/scenes.json` in the data folder holds every scene; check it with `sidegrid check <data folder>`. Sidegrid does the steps in their order, and a button runs a scene with the command `scenes.run`, ends it with `scenes.stop` and puts back what it changed with `scenes.back`. A step can't open more keys, fill the display, change what a widget remembers, or run, stop or go back from another scene, and a value can't choose the program or the game it starts. Text in `with` is written out, or is one value in braces and nothing beside it. All waits together are 300 seconds at most. A scene brings no permission: a program is started only when it's allowed in the settings, and a step that has to be held makes the whole scene held. With `when` a scene begins by itself once that has held for `for` seconds, and with `back` it goes back once that has been over for as long. Whoever runs it, stops it or has it go back in the meantime has the last word. Only sound (`audio.level`, `audio.mute`, `audio.use` and those of `wavelink.`), lights (`openrgb.`) and `wallpaper.set` can be in its steps, and what can be a microphone is only muted.",
    roots: ["scenes", "scene"],
    example: {
      text: {
        format: 1,
        scenes: [
          {
            id: "stream",
            title: "Start streaming",
            icon: "video",
            steps: [
              { do: { do: "obs.mic", with: { on: false } } },
              { do: { do: "obs.scene", with: { scene: "Live" } }, wait: 2, else: "go-on" },
              { do: { page: "stream" } },
            ],
          },
        ],
      },
      note: "A scene that unmutes the microphone in OBS, shows another OBS scene two seconds later and then opens a page. Written for this page: the repository holds no scenes file.",
    },
  },
];

// Every section belongs to the first page that reaches it. What is only a word or a pattern lives in the index.
const owner = new Map();
for (const page of PAGES) for (const r of page.roots) owner.set(r, page.file);
for (const s of sections.values()) if (s.named) owner.set(s.id, "README");

function reach(start, visit, seen = new Set(), stop = []) {
  for (const id of start) {
    if (seen.has(id) || stop.includes(id)) continue;
    seen.add(id);
    visit(id);
    reach(sections.get(id).deps, visit, seen, stop);
  }
  return seen;
}

const pageSections = {};
for (const page of PAGES) {
  const list = [];
  for (const r of page.roots) {
    if (!sections.has(r)) throw new Error(`${page.file}: ${r} is no section`);
    reach(
      [r],
      (id) => {
        if (!owner.has(id)) owner.set(id, page.file);
        if (owner.get(id) === page.file && !list.includes(id)) list.push(id);
      },
      new Set(),
    );
  }
  pageSections[page.file] = list;
}
const smallTypes = [...sections.values()].filter((s) => s.named).sort((a, b) => byName(a.title, b.title));

// ---- words

const firstSentence = (text) => text.match(/^.*?[.!?](?=\s|$)/s)?.[0] ?? text;
const cell = (text) => text.replaceAll("|", "\\|").replaceAll("\n", " ");
const plain = (text) => text.replace(/</g, "\\<");
const code = (v) => (v === "" ? '`""`' : `\`${typeof v === "string" ? v : JSON.stringify(v)}\``);
const list = (parts) => (parts.length < 3 ? parts.join(" or ") : `${parts.slice(0, -1).join(", ")} or ${parts.at(-1)}`);
const and = (parts) =>
  parts.length < 3 ? parts.join(" and ") : `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`;
const range = (n) =>
  n.minimum !== undefined && n.maximum !== undefined
    ? ` (${n.minimum} to ${n.maximum})`
    : n.minimum !== undefined
      ? ` (at least ${n.minimum})`
      : n.maximum !== undefined
        ? ` (at most ${n.maximum})`
        : "";

// A pattern that people have to know is written in words, so nobody has to read it as a pattern.
const PATTERN_WORDS = {
  "^([01]\\d|2[0-3]):[0-5]\\d$": "a time written `HH:MM`, such as `22:00`",
  "^[a-z0-9][a-z0-9-]{0,47}$": "a name: small letters, digits and dashes, at most 48",
  "^\\{[a-z0-9-]+\\}$": "`{option}`",
  "^sha256:[0-9a-f]{64}$": "`sha256:` and 64 hex digits",
  "^[a-z]{2}(-[A-Z]{2})?$": "a language such as `en` or `en-GB`",
  "^[A-Za-z0-9+/_-]{40,120}={0,2}$": "a public key, as its signer gives it: letters, digits and `+ / - _`",
  "^https?://\\S+$": "a web address starting with `http://` or `https://`",
  "^https://\\S+$": "a web address starting with `https://`",
};

/** What a field takes, in words and links. `href` turns a section id into a link target. */
function phrase(node, key, href) {
  if (node.$ref) {
    const d = deref(node, key);
    const section = [...sections.values()].find((s) => s.node === d.node);
    return section ? (href ? `[${section.title}](${href(section.id)})` : section.title) : phrase(d.node, d.key, href);
  }
  const own = node.title ? sections.get(`~${node.title}`) : undefined;
  if (own) return href ? `[${own.title}](${href(own.id)})` : own.title;
  if (node.const !== undefined) return code(node.const);
  if (node.enum) return node.enum.length > 1 ? `${list(node.enum.map(code))}` : code(node.enum[0]);
  const alts = node.anyOf ?? node.oneOf;
  if (alts) return list([...new Set(alts.map((a) => phrase(a, key, href)))]);
  if (Array.isArray(node.type)) return list(node.type.map((t) => phrase({ type: t }, key, href)));
  switch (node.type) {
    case "string":
      return PATTERN_WORDS[node.pattern] ?? "text";
    case "number":
      return `number${range(node)}`;
    case "integer":
      return `whole number${range(node)}`;
    case "boolean":
      return "`true` or `false`";
    case "null":
      return "`null`";
    case "array":
      return node.items ? `list of ${phrase(node.items, key, href)}` : "list";
    case "object":
      return node.additionalProperties && typeof node.additionalProperties === "object"
        ? `object of ${phrase(node.additionalProperties, key, href)}, by name`
        : "object";
    default:
      return "anything";
  }
}

function describe(node, key) {
  const d = deref(node, key);
  return node.description ?? d.node.description ?? "";
}

// ---- tables

const linked = (node) => [...sections.values()].some((s) => s.node === node);

function rowsOf(node, key, href, prefix, lead, out) {
  const required = node.required ?? [];
  for (const [name, prop] of Object.entries(node.properties ?? {})) {
    const d = deref(prop, key);
    const does =
      (prop.description ??
        (name === lead ? node.description : undefined) ??
        (linked(d.node) && d.node.description ? firstSentence(d.node.description) : d.node.description) ??
        (prop.const !== undefined ? `Always ${code(prop.const)}.` : "")) ||
      "—";
    const extra = prop.default !== undefined ? ` Default: ${code(prop.default)}.` : "";
    out.push({
      name: `${prefix}${name}`,
      takes: phrase(prop, key, href),
      does: `${does}${extra}`,
      needed: required.includes(name),
    });
    if (!prop.$ref && prop.properties && !prop.title) rowsOf(prop, key, href, `${prefix}${name}.`, undefined, out);
  }
  return out;
}

function table(rows, compact = false) {
  if (compact)
    return [
      ...rows.map(
        (r) => `- \`${r.name}\` (${r.takes}${r.needed ? ", needed" : ""})${r.does ? `: ${plain(r.does)}` : ""}`,
      ),
    ];
  return [
    "| Field | Takes | What it does | Needed |",
    "| --- | --- | --- | --- |",
    ...rows.map((r) => `| \`${r.name}\` | ${cell(r.takes)} | ${cell(plain(r.does))} | ${r.needed ? "yes" : "no"} |`),
  ];
}

const sectionOf = (node) => [...sections.values()].find((s) => s.node === node);

// Forms that start with the same fields (every kind of setting has an id and a title) say them once, in the choice they come from.
const sharedBy = new Map();
for (const s of sections.values()) {
  const alts = s.node.anyOf ?? s.node.oneOf;
  if (!alts) continue;
  const targets = alts.map((a) => sectionOf(deref(a, s.key).node));
  if (!targets.every((t) => t?.node.properties && !t.node.allOf)) continue;
  const rows = targets.map((t) => rowsOf(t.node, t.key, (id) => id, "", undefined, []));
  const sign = (r) => json([r.name, r.takes, r.does, r.needed]);
  const names = rows[0].filter((r) => rows.every((rs) => rs.some((x) => sign(x) === sign(r)))).map((r) => r.name);
  if (names.length < 2) continue;
  for (const t of targets) {
    const have = sharedBy.get(t.id);
    if (!have || have.size < targets.length) sharedBy.set(t.id, { parent: s, size: targets.length, names });
  }
}
const sharedFor = (s) => [...sharedBy.values()].find((x) => x.parent === s);

const whatIs = (s) =>
  s.node.description ?? (s.node.required ? `An object with ${and(s.node.required.map(code))}.` : "");

function sectionText(s, href, level) {
  const link = (t) => (href ? `[${t.title}](${href(t.id)})` : t.title);
  const out = [`${"#".repeat(level)} ${s.title}`, ""];
  const node = s.node;
  if (node.description) out.push(plain(node.description), "");
  if (s.named) {
    if (node.enum) out.push(`The words: ${node.enum.map(code).join(", ")}.`, "");
    else if (node.anyOf || node.oneOf) out.push(`It takes ${phrase(node, s.key, href)}.`, "");
    return out;
  }
  if (node.type === "object" && !node.properties) {
    out.push(
      `The names: ${phrase(node.propertyNames, s.key, href)}.`,
      "",
      `What each takes: ${phrase(node.additionalProperties, s.key, href)}.`,
      "",
    );
  }
  if (node.properties) {
    const lead = node.allOf ? node.required?.[0] : undefined;
    const have = sharedBy.get(s.id);
    if (lead) out.push(`It starts with the word \`${lead}\`.`, "");
    const rows = rowsOf(node, s.key, href, "", lead, []).filter((r) => !have?.names.includes(r.name));
    if (rows.length) out.push(...table(rows, !href), "");
    if (have) out.push(`It also has the fields every form of ${link(have.parent)} has.`, "");
  }
  if (node.allOf) {
    const parts = node.allOf.map((part) => link(sectionOf(deref(part, s.key).node)));
    out.push(`It also takes everything in ${and(parts)}.`, "");
  }
  const alts = node.anyOf ?? node.oneOf;
  if (alts) {
    const targets = alts.map((a) => sectionOf(deref(a, s.key).node));
    if (targets.every(Boolean)) {
      const leads = targets.map((t) => (t.node.properties?.type ? t.node.properties.type.const : t.node.required?.[0]));
      const showLead = leads.every((l) => l !== undefined);
      const what = (t) =>
        t.node.properties.type ? `\`type: ${t.node.properties.type.const}\`` : `\`${t.node.required[0]}\``;
      if (href) {
        out.push(
          showLead ? "| Starts with | Form | What it is |" : "| Form | What it is |",
          showLead ? "| --- | --- | --- |" : "| --- | --- |",
          ...targets.map(
            (t) => `| ${showLead ? `${what(t)} | ` : ""}${link(t)} | ${cell(plain(firstSentence(whatIs(t))))} |`,
          ),
          "",
        );
      } else {
        out.push(
          ...targets.map((t) => `- ${showLead ? `${what(t)}: ` : ""}${link(t)}. ${plain(firstSentence(whatIs(t)))}`),
          "",
        );
      }
      const shared = sharedFor(s);
      if (shared) {
        const first = targets.find((t) => sharedBy.get(t.id)?.parent === s);
        const rows = rowsOf(first.node, first.key, href, "", undefined, []).filter((r) =>
          shared.names.includes(r.name),
        );
        out.push("Every one of them also has:", "", ...table(rows, !href), "");
      }
    } else {
      out.push("It is one of:", "");
      const objects = [];
      for (const a of alts) {
        const d = deref(a, s.key);
        const target = sectionOf(d.node);
        const about = describe(a, s.key) ? `: ${plain(firstSentence(describe(a, s.key)))}` : "";
        if (target) out.push(`- ${link(target)}${about}`);
        else if (d.node.properties) {
          out.push("- an object, with the fields below");
          objects.push(d.node);
        } else out.push(`- ${phrase(a, s.key, href)}${about}`);
      }
      out.push("");
      for (const o of objects) out.push(...table(rowsOf(o, s.key, href, "", undefined, []), !href), "");
    }
  }
  return out;
}

// ---- examples and values

function findDeep(value, test) {
  if (value === null || typeof value !== "object") return undefined;
  if (!Array.isArray(value) && test(value)) return value;
  for (const v of Object.values(value)) {
    const found = findDeep(v, test);
    if (found) return found;
  }
  return undefined;
}

function pick(spec) {
  if (spec.text) return { value: spec.text, source: null };
  let value = JSON.parse(read(spec.file));
  if (spec.at) for (const step of spec.at.split(".")) value = value[step];
  if (spec.cut) value = spec.cut(value);
  return { value, source: spec.file };
}

function exampleText(spec, level = 2) {
  const out = [`${"#".repeat(level)} An example`, ""];
  for (let one = spec; one; one = one.second) {
    const shown = pick(one);
    if (one.note) out.push(one.note, "");
    out.push("```json", pretty(shown.value), "```", "");
    if (shown.source) out.push(`From \`${shown.source}\`${one.cut ? ", cut down" : ""}.`, "");
  }
  return out;
}

/** What is there three times is listed once: a card can show OBS, Meld Studio, or whichever is on air. */
const TWICE = /^onair\.(obs|meld)\./;
/** Only a scene can do these (foreign.rs), so a guide doesn't offer them. */
const OF_SCENE = new Set(["wallpaper.set", "monitors.arrange"]);
const ONCE = "Each is there as `onair.obs.…` and `onair.meld.…` too, for one of the two.";

function valuesText(level, compact = false) {
  const out = [];
  const dir = join(root, "builtin/sources");
  for (const name of readdirSync(dir).sort(byName)) {
    const s = JSON.parse(read(`builtin/sources/${name}/source.json`));
    // One that is only a way in: what it reads is another's values.
    if (!s.values && !s.commands) continue;
    if (!compact) out.push(`${"#".repeat(level)} ${s.title}`, "", plain(s.about ?? ""), "");
    const every = Object.entries(s.values ?? {});
    const values = every.filter(([k]) => !TWICE.test(k));
    const once = values.length < every.length;
    if (compact) {
      const commands = Object.keys(s.commands ?? {}).flatMap((k) => (OF_SCENE.has(k) ? [] : [`\`${k}\``]));
      if (values.length + commands.length === 0) continue;
      out.push(
        `- **${s.title}**: ${values.map(([k]) => `\`${k}\``).join(", ")}.${once ? ` ${ONCE}` : ""}${commands.length ? ` Commands: ${commands.join(", ")}.` : ""}`,
      );
      continue;
    }
    if (values.length) {
      out.push("| Name | What it is | Takes |", "| --- | --- | --- |");
      for (const [k, v] of values) out.push(`| \`${k}\` | ${cell(plain(v.label ?? ""))} | ${cell(valueKind(v))} |`);
      out.push("");
      if (once) out.push(ONCE, "");
    }
    const commands = Object.entries(s.commands ?? {});
    if (commands.length) {
      out.push("| Command | What it does | Needs |", "| --- | --- | --- |");
      for (const [k, c] of commands) {
        const needs = Object.entries(c.with ?? {}).map(([n, t]) => `${n} (${typeof t === "string" ? t : t.type})`);
        out.push(`| \`${k}\` | ${cell(plain(c.title ?? ""))} | ${needs.join(", ") || "nothing"} |`);
      }
      out.push("");
    }
  }
  return out;
}

function valueKind(v) {
  const type = v.type ?? "number";
  if (type === "list") return `list of items with ${Object.keys(v.fields ?? {}).join(", ")}`;
  if (type === "word") return `word: ${Object.keys({ ...v.states, ...v.map }).join(", ")}`;
  return v.unit ? `${type}, ${v.unit}` : type;
}

// ---- what the tools know themselves

/** The widgets that come with Sidegrid. */
function widgetsText(level) {
  const rows = readdirSync(join(root, "builtin/widgets"))
    .sort(byName)
    .map((name) => {
      const { title, about = "", size = {}, settings = [] } = JSON.parse(read(`builtin/widgets/${name}/widget.json`));
      const by = (one) => (one ? `${one.width} x ${one.height}` : "—");
      const ids = settings.map(({ id }) => `\`${id}\``).join(", ");
      return `| \`sidegrid/${name}\` | ${cell(plain(title))}: ${cell(plain(firstSentence(about)))} | ${by(size.min)} | ${ids || "none"} |`;
    });
  return [
    `${"#".repeat(level)} The widgets Sidegrid brings`,
    "",
    "The least size is in px. The settings are those a card can give.",
    "",
    "| Name | What it shows | Least size | Settings |",
    "| --- | --- | --- | --- |",
    ...rows,
    "",
  ];
}

// What each mark of a drawing does. The checker has the list of them, and one that isn't here stops this tool.
const MARKS = {
  "data-stroke": 'always `"value"`: the line of this shape is drawn from its start as far as the value has come',
  "data-fill": 'only the full part of this shape is seen, and it fills `"up"`, `"down"`, `"left"` or `"right"`',
  "data-rotate": 'turns from the first angle to the second, in degrees, about `data-at`: `"-120 120"`',
  "data-at": 'the point a turn or a size starts from, in the numbers of the `viewBox`: `"60 60"`',
  "data-move": 'moves by so much at the full value, across and down: `"0 -140"`',
  "data-scale": 'grows from the first size to the second, about `data-at`: `"0.2 1"`',
  "data-show": "is only seen in these states: the words of the drawing, with a space between",
  "data-slot": "a `<rect>` that isn't drawn: the app writes in its place",
  "data-on": "on a slot: the name of the colour that lies behind it, so that its text can be read there",
  "data-loop": 'moves by itself: `"spin 8"`, see "What moves in a drawing" on the page of the theme file',
  "data-repeat": '`"cell"`, on the `<g>` that is one cell of a bar: it is drawn once for each',
  "data-slice":
    'on the `<svg>` of a card: how far in from each side its corners reach, such as `"24"`. `data-out` beside it says how far the frame reaches outside the card',
  "data-sides": '`"repeat"`, beside `data-slice`: the sides repeat and are not stretched',
};
const DRAWN = {
  Gauge: ["gauge", "every gauge", "something that moves with the value, and a slot for the number"],
  Bar: ["bar", "every bar", "a group with `data-repeat`, and something that shows how full it is"],
  Fader: ["fader", "every fader", "a handle with `data-move`"],
  Toggle: ["toggle", "every switch", "on and off that look different"],
  Lamp: ["lamp", "every lamp", "states that look different"],
  Card: ["card", "the frame of every card", "`data-slice` on its `<svg>`"],
};

/** The words of a list in the checker. */
function wordsOf(text, start) {
  const from = text.indexOf(start);
  if (from < 0) throw new Error(`drawing.rs has no ${start}`);
  const open =
    text.indexOf("&[", from) >= 0 && start.includes("=>") ? text.indexOf("&[", from) : text.indexOf("= [", from);
  return [...text.slice(open, text.indexOf("]", open)).matchAll(/"([^"]+)"/g)].map(([, word]) => word);
}

function drawingsText(level) {
  const rust = read("crates/sidegrid-formats/src/drawing.rs");
  const marks = wordsOf(rust, "const MARKS:");
  for (const mark of marks) if (!MARKS[mark]) throw new Error(`${mark} has no words in tools/docs.mjs`);
  for (const mark of Object.keys(MARKS)) if (!marks.includes(mark)) throw new Error(`the checker has no ${mark}`);
  const words = (list) => list.map((word) => `\`${word}\``).join(", ");
  const [slots, art] = [wordsOf(rust, "const SLOTS:"), wordsOf(rust, "pub const WEATHER:")];
  return [
    `${"#".repeat(level)} A drawing of your own`,
    "",
    "A file in `drawings/` with one of these names is drawn in the place of what Sidegrid draws, wherever a widget has one. Nothing in `theme.json` names it. What it needs is what makes it show anything at all.",
    "",
    "| File | In the place of | It needs | Words of `data-show` |",
    "| --- | --- | --- | --- |",
    ...Object.entries(DRAWN).map(([kind, [file, of, needs]]) => {
      return `| \`${file}.svg\` | ${of} | ${needs} | ${words(wordsOf(rust, `Self::${kind} => &[`))} |`;
    }),
    "",
    `The weather is \`art-<word>.svg\`, with these words: ${words(art)}. Any other name is a drawing of yours, which a \`fill\`, an ornament or \`vary\` names. \`vary\` deals out two or more gauges among the cards; for one that is on all of them, call it \`gauge.svg\`.`,
    "",
    `Colours are the names of colours, such as \`fill="accent"\`. A drawing moves by marks on its shapes:`,
    "",
    "| Mark | What it does |",
    "| --- | --- |",
    ...marks.map((mark) => `| \`${mark}\` | ${cell(MARKS[mark])} |`),
    "",
    `The slots of a gauge are ${words(slots)}. A gauge with a needle, \`drawings/gauge.svg\`:`,
    "",
    "```xml",
    ...GAUGE,
    "```",
    "",
  ];
}
const GAUGE = [
  '<svg viewBox="0 0 120 120">',
  '  <path d="M24 96A50 50 0 1 1 96 96" fill="none" stroke="track" stroke-width="8"/>',
  '  <path d="M24 96A50 50 0 1 1 96 96" fill="none" stroke="lit" stroke-width="8" data-stroke="value"/>',
  '  <path d="M58 60L60 20L62 60Z" fill="accent" data-rotate="-134 134" data-at="60 60"/>',
  '  <rect data-slot="number" x="30" y="66" width="60" height="26"/>',
  '  <rect data-slot="label" x="30" y="94" width="60" height="14"/>',
  "</svg>",
];

// ---- the pages and the guides

const PAGE_FILE = Object.fromEntries([...PAGES.map((p) => [p.file, `${p.file}.md`]), ["README", "README.md"]]);
const GUIDE_FILES = {
  widget: "guide-widgets",
  theme: "guide-themes",
  plugin: "guide-plugins",
  screen: "guide-screens",
};

function pageText(page) {
  const href = (id) =>
    `${owner.get(id) === page.file ? "" : PAGE_FILE[owner.get(id)]}#${slugOf(sections.get(id).title)}`;
  const out = [BANNER, "", `# ${page.title}`, "", page.intro, ""];
  if (page.after) out.push(...page.after, "");
  out.push(...exampleText(page.example));
  if (page.extra) out.push(...page.extra);
  if (page.drawings) out.push(...drawingsText(2));
  if (page.widgets) out.push(...widgetsText(2));
  out.push("Back to [the index](README.md).", "");
  for (const id of pageSections[page.file]) out.push(...sectionText(sections.get(id), href, 2));
  if (page.values) {
    out.push(
      "## The values Sidegrid brings",
      "",
      "These are the values of Sidegrid's own sources. A widget reads them by name.",
      "",
    );
    out.push(...valuesText(3));
  }
  return finish(out);
}

function readme() {
  const href = (id) => `#${slugOf(sections.get(id).title)}`;
  const out = [
    BANNER,
    "",
    "# The formats of Sidegrid",
    "",
    "A package is a folder of small JSON files, and these pages say what each file may hold: what every field takes, what it does, and whether it is needed.",
    "",
    "Start with [the guide to widgets](guide-widgets.md) or [the guide to themes](guide-themes.md). `sidegrid new` makes a folder that is ready to fill in, with the guide for it and all it may hold in one file, `AGENTS.md`, `sidegrid check` reads it and says what is wrong, and `sidegrid picture` draws it with made-up values. `sidegrid preview` shows the same in your browser while you write it.",
    "",
    "## The pages",
    "",
    "| Page | What it is |",
    "| --- | --- |",
    ...PAGES.map((p) => `| [${p.title}](${p.file}.md) | ${p.blurb} |`),
    "",
    "## The guides",
    "",
    "| Guide | For |",
    "| --- | --- |",
    "| [Widgets](guide-widgets.md) | Making a widget, and what makes a good one |",
    "| [Themes](guide-themes.md) | Making a theme, and what makes a good one |",
    "| [Plugins](guide-plugins.md) | Bringing values from a server or an account |",
    "| [Screens](guide-screens.md) | Making a ready-made screen |",
    "| [Remotes](guide-remotes.md) | Changing what the displays show from a script, a phone or a key |",
    "",
    "## What stays",
    "",
    "The formats are frozen since December 2026. A field stays, means what it means and needs no more than it does, and a later version only adds to them: what you make now is read by every version that comes. The same holds for [what a remote sends and is told](guide-remotes.md), but not for the limits it names as today's.",
    "",
    "What a later beta adds isn't part of this until a finished version has it.",
    "",
    "## How the pages read",
    "",
    '- A field in `code` is written as it is; a word in `code` in the second column is written as text in quotes, such as `"center"`.',
    "- A field that is needed has to be there. One that is not needed can be left out, and what it does then is said in its row.",
    "- Everything that has fields of its own is described once, and linked where it is used.",
    '- A file with `"format": 2`, or a package that `needs` a later Sidegrid, is not broken: an older Sidegrid says so, as in "this needs Sidegrid 2027.105.1", and touches nothing. So a package that uses what came with a later version names that version under `needs`.',
    "- `savedBy` is Sidegrid's own word, in every file it saves: the version that did. When an older one can't read such a file it leaves it as it is, and says which version to go back to. In a package it says nothing, so leave it out.",
    "- The settings of the app itself (`state/settings.json`, `state/connections.json` and `state/displays.json`) are written by the app and are not described here.",
    "",
    "## Small types",
    "",
    "Names and words that many fields take.",
    "",
  ];
  for (const s of smallTypes) out.push(...sectionText(s, href, 3));
  return finish(out);
}

function finish(lines) {
  return `${lines
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trimEnd()}\n`;
}

function guide(kind, roots, values, stop = [], extra = []) {
  const hand = read(`${DOCS}/${GUIDE_FILES[kind]}.md`);
  if (/\]\([^)#]*\.md/.test(hand))
    throw new Error(`${GUIDE_FILES[kind]}.md links to a page, and a guide is read alone`);
  const href = null; // a guide is read alone, and its headings carry the names
  const out = [
    BANNER,
    "",
    hand.trimEnd(),
    "",
    "# Reference",
    "",
    "Everything a file of this kind may hold. Each thing is described once and linked where it is used.",
    "",
  ];
  const ids = [...reach(roots, () => {}, new Set(), stop)].filter((id) => !sections.get(id).named);
  const small = [...reach(roots, () => {}, new Set(), stop)].filter((id) => sections.get(id).named);
  for (const id of ids) out.push(...sectionText(sections.get(id), href, 2));
  if (small.length) {
    out.push("## Names and words", "");
    for (const id of small.sort((a, b) => byName(sections.get(a).title, sections.get(b).title)))
      out.push(...sectionText(sections.get(id), href, 3));
  }
  if (values)
    out.push("## The values Sidegrid brings", "", "A widget reads these by name.", "", ...valuesText(3, true));
  out.push(...extra);
  const text = finish(out);
  if (Buffer.byteLength(text) > MAX_GUIDE)
    throw new Error(`the ${kind} guide is ${Buffer.byteLength(text)} bytes, over ${MAX_GUIDE}`);
  return text;
}

const outputs = {};
for (const page of PAGES) outputs[`${DOCS}/${page.file}.md`] = pageText(page);
outputs[`${DOCS}/README.md`] = readme();
outputs[`${GUIDES}/widget.md`] = guide("widget", ["widget"], true);
outputs[`${GUIDES}/theme.md`] = guide("theme", ["theme"], false, [], drawingsText(2));
outputs[`${GUIDES}/plugin.md`] = guide("plugin", ["plugin", "answer"], false);
outputs[`${GUIDES}/screen.md`] = guide("screen", ["screen"], true, ["element"], widgetsText(2));

if (process.argv.includes("--check")) {
  const stale = Object.entries(outputs).filter(([file, text]) => {
    const path = join(root, file);
    return !existsSync(path) || readFileSync(path, "utf8").replaceAll("\r\n", "\n") !== text;
  });
  for (const [file] of stale) console.error(`${file} is out of date. Fix: node tools/docs.mjs`);
  process.exit(stale.length ? 1 : 0);
}

for (const [file, text] of Object.entries(outputs)) {
  const path = join(root, file);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
  console.log(`wrote ${file} (${Buffer.byteLength(text)} bytes)`);
}
