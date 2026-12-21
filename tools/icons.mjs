// Sidegrid's own icons for the pages, as data: read and cleaned when the pages are built, so a page only ever makes nodes of what is
// allowed here. `import icons from "virtual:icons"` gives them by name.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const FOLDER = fileURLToPath(new URL("../builtin/icons", import.meta.url));
const ID = "virtual:icons";

const number = /^-?\d*\.?\d+$/;
/** What each attribute may hold. */
const ALLOWED = {
  d: /^[MmLlHhVvCcSsQqTtAaZz\d\s,.-]+$/,
  transform: /^[a-z]+\([\d\s,.-]+\)( [a-z]+\([\d\s,.-]+\))*$/,
  fill: /^(none|currentColor)$/,
};
for (const name of ["x", "y", "x1", "y1", "x2", "y2", "cx", "cy", "r", "rx", "ry", "width", "height"])
  ALLOWED[name] = number;

/** An icon as its shapes, each with its attributes. Says what is wrong with one that has more in it. */
function shapes(file, text) {
  const inside = /^<svg viewBox="0 0 24 24">(.*)<\/svg>\s*$/s.exec(text)?.[1];
  if (inside === undefined) throw new Error(`${file} is not an icon of 24 by 24`);
  const found = [];
  const rest = inside.replace(/<(path|rect|circle|line|ellipse)((?: [\w-]+="[^"<>&]*")*)\s*\/>/g, (_, tag, written) => {
    const attributes = Object.fromEntries(
      [...written.matchAll(/ ([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]),
    );
    for (const [name, value] of Object.entries(attributes))
      if (!ALLOWED[name]?.test(value)) throw new Error(`${file} has ${name}="${value}", which an icon can't have`);
    found.push([tag, attributes]);
    return "";
  });
  if (rest.trim()) throw new Error(`${file} has something that an icon can't have: ${rest.trim().slice(0, 60)}`);
  return found;
}

export function icons() {
  return {
    name: "sidegrid-icons",
    resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
    load(id) {
      if (id !== `\0${ID}`) return undefined;
      const files = readdirSync(FOLDER).filter((file) => file.endsWith(".svg"));
      const all = files.map((file) => [file.slice(0, -4), shapes(file, readFileSync(join(FOLDER, file), "utf8"))]);
      return `export default ${JSON.stringify(Object.fromEntries(all))}`;
    },
    // Their licence goes wherever they go.
    generateBundle() {
      const source = readFileSync(join(FOLDER, "LICENSE.txt"));
      this.emitFile({ type: "asset", fileName: "assets/icons-license.txt", source });
    },
  };
}
