// The articles of Help: docs/help/, as people read them on GitHub, made into what the studio shows. The list of them is docs/help/README.md.
//   node tools/help.mjs          writes the lists in them that are made from the files: widgets, shortcuts, connections, settings
//   node tools/help.mjs --check  writes nothing. Exits 1 when such a list is out of date, and when a link leads nowhere
// `import … from "virtual:help"` gives the articles, and "virtual:help/list" only what they are called. A problem in them stops the build.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { runnerImport } from "vite";
import { LISTS, widgets } from "./help/lists.mjs";
import { read, runsOf } from "./help/read.mjs";

const FOLDER = "docs/help";
const LIST = "README.md";
/** What is left at an address that was public: the released news links to it. It only says where the article is now. */
const MOVED = ["new-in-2.md"];
const MADE = /(<!-- made: (\w+) -->\n)[\s\S]*?(<!-- end -->)/g;
/** Of the window for Settings, which has keys of its own, and of the browser that a display is in. */
const OTHER_KEYS = ["Ctrl+F", "F11"];

/** What Help takes from the studio. Its files are the page's, so it is Vite that reads them. */
async function studio() {
  const file = resolve("tools/help/studio.mjs").replaceAll("\\", "/");
  return (await runnerImport(file, { configFile: false, logLevel: "error" })).module;
}

/** Every file, with its lists as they are now. */
function files(from) {
  const names = readdirSync(FOLDER).filter((name) => name.endsWith(".md") && !MOVED.includes(name));
  return names.map((name) => {
    const is = readFileSync(`${FOLDER}/${name}`, "utf8").replaceAll("\r\n", "\n");
    const text = is.replace(MADE, (_, before, list, after) => {
      if (!Object.hasOwn(LISTS, list)) throw new Error(`${FOLDER}/${name}: there is no list of ${list}`);
      return `${before}\n${LISTS[list](from).join("\n").trimEnd()}\n\n${after}`;
    });
    return { name, is, text };
  });
}

const headingsOf = ({ blocks }) => blocks.filter(({ is }) => is === "heading");

/** All that Help shows, and what is wrong in it: `file:line: what`. */
function helpOf(from) {
  const wrong = [];
  const articles = new Map();
  for (const { name, text } of files(from)) {
    const say = (line, what) => wrong.push(`${FOLDER}/${name}:${line}: ${what}`);
    articles.set(name, { id: name.replace(/\.md$/, ""), ...read(text, say), say });
  }
  const list = articles.get(LIST);
  if (!list) throw new Error(`${FOLDER}/${LIST} isn't there: it is the list of the articles`);
  articles.delete(LIST);

  const { SECTIONS, GROUPS, SHORTCUTS, keysOf } = from;
  const places = new Set(SECTIONS.flatMap(({ id, parts = [] }) => [id, ...parts.map((part) => `${id}/${part}`)]));
  const groups = new Set(GROUPS.map(({ id }) => id));
  const keys = new Set(Object.entries(SHORTCUTS).flatMap(([id, one]) => [keysOf(id), ...one.keys, ...OTHER_KEYS]));

  /** Where a link leads, as the studio goes there. Undefined: nowhere. */
  const targetOf = (own, to) => {
    if (to.startsWith("https://")) return URL.canParse(to) ? { kind: "out", to } : undefined;
    const [scheme, place] = to.split(/:(.*)/);
    if (scheme === "studio") return places.has(place) ? { kind: "studio", to: place } : undefined;
    if (scheme === "settings") return groups.has(place) ? { kind: "settings", to: place } : undefined;
    const [file, heading] = to.split("#");
    const article = file === "" ? own : articles.get(file);
    if (!article || (heading !== undefined && !headingsOf(article).some(({ id }) => id === heading))) return undefined;
    return { kind: "help", to: heading === undefined ? article.id : `${article.id}/${heading}` };
  };
  for (const own of [list, ...articles.values()]) {
    for (const { run, line } of runsOf(own.blocks)) {
      if (run.is === "keys") {
        const written = run.keys.join("+");
        const isSaid = run.keys.length === 1 && !/^F\d/.test(written);
        if (!isSaid && !keys.has(written)) own.say(line, `the studio has no shortcut ${written}`);
      }
      if (run.is !== "link") continue;
      const target = targetOf(own, run.to);
      if (target) Object.assign(run, target);
      else own.say(line, `the link to ${run.to} leads nowhere`);
    }
    for (const block of own.blocks)
      if (block.is === "picture" && !existsSync(`${FOLDER}/${block.src}`))
        own.say(block.line, `there is no picture ${block.src}`);
  }

  const themes = [];
  for (const block of list.blocks) {
    if (block.is === "heading") themes.push({ title: block.text, articles: [] });
    if (block.is !== "list") continue;
    for (const [i, [link]] of block.items.entries()) {
      const line = block.lines[i];
      const article = articles.get(`${link?.to}.md`);
      if (link?.is !== "link" || !article) list.say(line, "a line in the list is a link to an article");
      else if (link.runs.join("") !== article.title) list.say(line, `${link.to} is called “${article.title}”`);
      else themes.at(-1)?.articles.push(article.id);
    }
  }
  const listed = themes.flatMap((theme) => theme.articles);
  for (const { id, say } of articles.values()) if (!listed.includes(id)) say(1, `it isn't in the list, ${LIST}`);

  // Each built-in widget has a heading of its own in the list of them.
  const own = headingsOf(articles.get("widgets.md") ?? { blocks: [] }).filter(({ level }) => level === 3);
  const headings = widgets(from).map(({ name, title }, i) => {
    if (own[i]?.text !== title) wrong.push(`${FOLDER}/widgets.md: the list of widgets isn't in it, or has more in it`);
    return [name, `widgets/${own[i]?.id}`];
  });
  const plain = ({ line: _, lines: __, ...block }) => block;
  return {
    wrong: [...new Set(wrong)],
    themes,
    widgets: Object.fromEntries(headings),
    articles: listed.map((id) => {
      const { title, blocks } = articles.get(`${id}.md`);
      return { id, title, blocks: blocks.map(plain) };
    }),
  };
}

/** The same, for who can't go on with a mistake in it. */
async function whole() {
  const help = helpOf(await studio());
  if (help.wrong.length > 0) throw new Error(`Help has mistakes in it:\n${help.wrong.join("\n")}`);
  return help;
}

const [ALL, NAMES] = ["virtual:help", "virtual:help/list"];

function moduleOf({ articles, themes, widgets }) {
  const pictures = [...new Set(articles.flatMap(({ blocks }) => blocks.flatMap(({ src }) => src ?? [])))];
  const address = (src) => JSON.stringify(`${resolve(FOLDER, src).replaceAll("\\", "/")}?url`);
  return [
    ...pictures.map((src, i) => `import p${i} from ${address(src)};`),
    `export const pictures = { ${pictures.map((src, i) => `${JSON.stringify(src)}: p${i}`).join(", ")} };`,
    ...Object.entries({ articles, themes, widgets }).map(
      ([name, it]) => `export const ${name} = ${JSON.stringify(it)};`,
    ),
  ].join("\n");
}

const listOf = ({ articles }) =>
  articles.map((one) => ({ id: one.id, title: one.title, headings: headingsOf(one).map(({ text }) => text) }));

export const help = () => ({
  name: "sidegrid-help",
  resolveId: (id) => (id === ALL || id === NAMES ? `\0${id}` : undefined),
  async load(id) {
    if (id !== `\0${ALL}` && id !== `\0${NAMES}`) return undefined;
    for (const name of readdirSync(FOLDER)) if (name.endsWith(".md")) this.addWatchFile(resolve(FOLDER, name));
    const all = await whole();
    return id === `\0${ALL}` ? moduleOf(all) : `export default ${JSON.stringify(listOf(all))};`;
  },
});

if (process.argv[1] && resolve(process.argv[1]) === resolve("tools/help.mjs")) {
  const from = await studio();
  const old = files(from).filter(({ is, text }) => is !== text);
  if (process.argv.includes("--check")) {
    const { wrong } = helpOf(from);
    for (const { name } of old)
      wrong.push(`${FOLDER}/${name}: a list in it is out of date. node tools/help.mjs makes it`);
    if (wrong.length > 0) {
      console.error(wrong.join("\n"));
      process.exit(1);
    }
  } else for (const { name, text } of old) writeFileSync(`${FOLDER}/${name}`, text);
}
