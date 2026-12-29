// The lists in Help that are made from what they are of, as Markdown: what an article has between `<!-- made: widgets -->` and
// `<!-- end -->`.
import { readdirSync, readFileSync } from "node:fs";

/** An http address in a step is an example of one at home: code, so that nobody makes a link of it. */
const asText = (step) => step.replace(/http:\/\/[^\s]*[^\s.,]/g, "`$&`");

const byTitle = (a, b) => a.title.localeCompare(b.title);
const under = (title, lines) => [`## ${title}`, "", ...lines, ""];

/** Each of the built-in ones of a kind, with its folder's name. */
const builtin = (what, file) =>
  readdirSync(`builtin/${what}`, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map(({ name }) => ({ id: name, ...JSON.parse(readFileSync(`builtin/${what}/${name}/${file}.json`, "utf8")) }));

/** Settings the studio doesn't show yet (web/studio/edit/card/panel.tsx), so nobody could find them. */
const NOT_SHOWN = { "web-page": ["keep"] };

const asked = (id, all) => (all.get(id)?.settings ?? []).filter((one) => !NOT_SHOWN[id]?.includes(one.id));

/** The built-in widgets as the studio lists them: by kind and by title. */
export function widgets({ widgetsOf }) {
  const sources = builtin("sources", "source");
  const all = new Map(builtin("widgets", "widget").map(({ id, ...doc }) => [id, doc]));
  const known = sources.flatMap(({ id: source, values = {} }) =>
    Object.entries(values).map(([id, { label }]) => ({ id, label, source })),
  );
  const parts = new Map([...all].map(([id, doc]) => [`sidegrid/${id}`, { name: `sidegrid/${id}`, doc }]));
  return widgetsOf({ widgets: parts, known, sources, packages: {} }).map((one) => ({
    ...one,
    asks: asked(one.name.split("/")[1], all).map(({ title }) => title),
  }));
}

function widgetList(studio) {
  const all = widgets(studio);
  return [...new Set(all.map(({ kind }) => kind))].flatMap((kind) =>
    under(
      kind,
      all
        .filter((one) => one.kind === kind)
        .flatMap(({ title, about, asks }) => {
          const chosen = [...new Set(asks)].join(", ");
          return [`### ${title}`, "", about, "", ...(chosen ? [`You choose: ${chosen}.`, ""] : [])];
        }),
    ),
  );
}

/** Every key in it is written as one. */
const asKeys = (keys) =>
  keys.replace(/(Ctrl|Shift|Alt)\+\S+|Ctrl|Shift|Enter|Insert|Arrows|Tab|Space|Del|Esc|F\d+|^\S$/g, "`$&`");

function shortcutList({ SECTIONS, SHORTCUTS, PRESSES, keysOf }) {
  const all = [...Object.entries(SHORTCUTS).map(([id, one]) => ({ ...one, keys: keysOf(id) })), ...PRESSES];
  const titleOf = (place) => (place === "all" ? "Everywhere" : SECTIONS.find(({ id }) => id === place).title);
  return [...new Set(all.flatMap((one) => one.in))].flatMap((place) =>
    under(titleOf(place), [
      "| Keys | What they do |",
      "| --- | --- |",
      ...all.filter((one) => one.in.includes(place)).map(({ keys, does }) => `| ${asKeys(keys)} | ${does} |`),
    ]),
  );
}

function connectionList() {
  // Rust Panel has one only for its key, and an article of its own.
  const listed = builtin("sources", "source").filter(({ id }) => id !== "rust-panel");
  const kinds = listed.flatMap(({ about, connection, places }) => {
    if (connection) return [{ ...connection, about: connection.about ?? about }];
    // What is after the first sentence is whose data it is.
    return places ? [{ ...places, about: about.replace(/\. .*/, ".") }] : [];
  });
  return kinds
    .sort(byTitle)
    .flatMap(({ title, about, setup = [], copy }) =>
      under(title, [
        about,
        ...(setup.length > 0 ? ["", ...setup.map((step, i) => `${i + 1}. ${asText(step)}`)] : []),
        ...(copy ? ["", `The address: \`${copy}\``] : []),
      ]),
    );
}

function settingList({ GROUPS, ROWS }) {
  return GROUPS.flatMap(({ id, title }) =>
    under(
      title,
      ROWS.filter(({ group }) => group === id).map((row) => `- **${row.title}.**${row.hint ? ` ${row.hint}` : ""}`),
    ),
  );
}

export const LISTS = {
  widgets: widgetList,
  shortcuts: shortcutList,
  connections: connectionList,
  settings: settingList,
};
