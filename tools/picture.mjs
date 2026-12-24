// Builds web/picture, the page that draws themes, widgets and screens with made-up values. It is in no installer, so the pages' own build
// leaves it out.
//   buildPicture(folder)   for the tests, which open it as a page and say in its address what they want
//   node tools/picture.mjs for the command `sidegrid picture`: all of it in one file, target/picture/page.html, which goes into the command
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { build } from "vite";
import { icons } from "./icons.mjs";
import { shapes } from "./shapes.mjs";

const ID = "virtual:worn";
const PACKAGES = "crates/sidegrid-formats/tests/fixtures/packages";
const PAGE = "target/picture/page.html";
/** The themes a picture can be drawn in: those that come with Sidegrid, and the ones the checker is tried on. */
const THEMES = {
  ...Object.fromEntries(readdirSync("builtin/themes").map((name) => [`sidegrid/${name}`, `builtin/themes/${name}`])),
  "f3nn3x.cyberspec/cyberspec": `${PACKAGES}/f3nn3x.cyberspec/themes/cyberspec`,
  "f3nn3x.anime/anime": `${PACKAGES}/f3nn3x.anime/themes/anime`,
  "f3nn3x.everything/all": `${PACKAGES}/f3nn3x.everything/themes/all`,
};

/** The fonts and pictures of a theme, by their names in its folder. */
const drawnWith = (folder) =>
  ["fonts", "images"].flatMap((inside) => {
    try {
      return readdirSync(join(folder, inside))
        .filter((name) => !name.endsWith(".txt"))
        .map((name) => `${inside}/${name}`);
    } catch {
      return [];
    }
  });

/** `import worn from "virtual:worn"` gives each theme by its name and its palettes, as the server would: checked, and its drawings clean. */
function worn(themes) {
  return {
    name: "sidegrid-worn",
    resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
    load(id) {
      if (id !== `\0${ID}`) return undefined;
      const folders = Object.values(themes);
      const asked = ["run", "--quiet", "--locked", "-p", "sidegrid-formats", "--example", "worn", "--"];
      const said =
        folders.length > 0 ? execFileSync("cargo", [...asked, ...folders], { maxBuffer: 64 * 1024 * 1024 }) : "{}";
      const all = JSON.parse(said);
      const named = Object.entries(themes).map(([name, folder]) => [name, all[folder]]);
      const files = Object.entries(themes).flatMap(([name, folder]) =>
        drawnWith(folder).map((file) => [`${name}/${file}`, `${resolve(folder, file).replaceAll("\\", "/")}?url`]),
      );
      return [
        ...files.map(([, path], i) => `import f${i} from ${JSON.stringify(path)};`),
        `export const files = {${files.map(([name], i) => `${JSON.stringify(name)}: f${i}`).join(", ")}};`,
        `export default ${JSON.stringify(Object.fromEntries(named))};`,
      ].join("\n");
    },
  };
}

const built = (themes, more) =>
  build({
    configFile: false,
    root: "web",
    logLevel: "warn",
    plugins: [react(), icons(), shapes(), worn(themes)],
    worker: { format: "es", plugins: () => [shapes()] },
    ...more,
    build: { ...more.build, rolldownOptions: { input: "web/picture/index.html" } },
  });

export const buildPicture = (outDir) => built(THEMES, { build: { outDir, emptyOutDir: true } });

/** What the page may do: run this one script and its worker, and nothing with a network. */
const rules = (script) =>
  [
    "default-src 'none'",
    `script-src 'sha256-${createHash("sha256").update(script).digest("base64")}' 'wasm-unsafe-eval'`,
    "worker-src blob:",
    "style-src 'unsafe-inline'",
    "img-src data: blob:",
    "font-src data: blob:",
    "connect-src data: blob:",
    "base-uri 'none'",
    "form-action 'none'",
  ].join("; ");

/** All of it in one file. The command puts what is to be drawn in the place of GIVEN. */
async function buildCommand() {
  const { output } = await built(
    {},
    {
      build: { write: false, assetsInlineLimit: () => true, cssCodeSplit: false },
      // A page from a file may start no worker that is a module.
      worker: { format: "iife", plugins: () => [shapes()] },
    },
  );
  const text = (one) => String(one.code ?? one.source);
  // Inside a script only this ends it, and in both places it is part of a text.
  // A null, which marks the texts of a widget's script, would be another character in HTML.
  const inside = (code) =>
    code.replaceAll("</script", "<\\/script").replaceAll("<!--", "<\\!--").replaceAll("\0", "\\x00");
  const only = (what, all) => {
    if (all.length !== 1) throw new Error(`the page has ${all.length} files that are ${what}, and has to have one`);
    return text(all[0]);
  };
  const scripts = output.filter(({ fileName }) => fileName.endsWith(".js"));
  const isWorker = ({ fileName }) => /(^|\/)worker-/.test(fileName);
  const main = inside(
    only(
      "its script",
      scripts.filter((one) => !isWorker(one)),
    ),
  );
  const worker = inside(only("its worker", scripts.filter(isWorker)));
  const style = only(
    "its style",
    output.filter(({ fileName }) => fileName.endsWith(".css")),
  );
  const page = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${rules(main)}">
<title>Pictures</title><style>${style}</style></head><body><div id="app"></div>
<script type="application/json" id="given">GIVEN</script>
<script type="text/plain" id="worker">${worker}</script>
<script type="module">${main}</script></body></html>
`;
  mkdirSync(dirname(PAGE), { recursive: true });
  // A command that draws meanwhile reads the old one or the new one, and never half of it.
  writeFileSync(`${PAGE}.new`, page);
  renameSync(`${PAGE}.new`, PAGE);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await buildCommand();
