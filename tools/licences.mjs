// Whose work is in Sidegrid and under which licence, from the lock files: node tools/licences.mjs [--check]
// Written to web/studio/settings/licences.txt, which Settings shows. `--check` only says whether it is right.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const FILE = "web/studio/settings/licences.txt";
/** What is installed. The others of ours are only used while it is built. */
const PROGRAMS = ["sidegrid-desktop", "sidegrid-server", "sidegrid-scripts", "sidegrid-agent", "sidegrid-cli"];
const NAMES = /^(licen[sc]e|copying|copyright|notice|unlicense)(?!.*\.(ya?ml|json|rs|[ch]|[cm]?[jt]s)$)/i;
/**
 * Those that truly have no text in them, each with a package that has the same one: another of the same people, or, where the licence names
 * nobody, any with that licence. Or, when there is none, whose copyright it is, as their repository says it.
 */
const WITHOUT = {
  "alloc-stdlib": { as: "alloc-no-stdlib" },
  "asn1-rs-impl": { as: "asn1-rs" },
  "jsonschema-graph": { as: "jsonschema" },
  "jsonschema-macros": { as: "jsonschema" },
  "jsonschema-macros-core": { as: "jsonschema" },
  "jsonschema-regex": { as: "jsonschema" },
  "jsonschema-value": { as: "jsonschema" },
  "rquickjs-core": { as: "rquickjs" },
  selectors: { as: "cssparser" },
  "touch-core": { mit: "2026 F3NN3X" },
  typespace: { as: "serde_tokenstream" },
  typify: { as: "serde_tokenstream" },
  "typify-impl": { as: "serde_tokenstream" },
  "typify-macro": { as: "serde_tokenstream" },
  "uuid-simd": { mit: "2021 Nugine" },
  vsimd: { mit: "2021 Nugine" },
  "webview2-com": { mit: "2021 Bill Avery" },
  "webview2-com-macros": { mit: "2021 Bill Avery" },
  "webview2-com-sys": { mit: "2021 Bill Avery" },
};
const mitOf = (whose) => `MIT License

Copyright (c) ${whose}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

const clean = (text) =>
  text
    .replace(/^\uFEFF/, "")
    .replaceAll("\r\n", "\n")
    .replace(/[ \t\f]+$/gm, "")
    .replace(/^\n+/, "")
    .trimEnd();

/** Every file of this name, also those of what a package has in it from others, such as QuickJS. */
const filesIn = (folder, under = "") =>
  readdirSync(join(folder, under), { withFileTypes: true }).flatMap((file) => {
    const name = `${under}${file.name}`;
    // A package of npm can have others in it, which are in the lock file on their own.
    if (file.isDirectory()) return file.name === "node_modules" ? [] : filesIn(folder, `${name}/`);
    return NAMES.test(file.name) ? [name] : [];
  });

/** The licence texts in the folder of a package. Where MIT can be chosen, it is, and the others aren't needed. */
function textsIn(folder, licence) {
  const all = filesIn(folder).sort((a, b) => (a < b ? -1 : 1));
  const files = all.filter((name) => !name.includes("/"));
  const others = all.filter((name) => name.includes("/"));
  const mit = files.filter((name) => /mit/i.test(name));
  const isChosen = /\bMIT\b/.test(licence) && !/\bAND\b/.test(licence) && mit.length > 0;
  const names = [...(isChosen ? mit : files), ...others];
  return names.map((name) => clean(readFileSync(join(folder, name), "utf8"))).filter(Boolean);
}

function ofCargo() {
  const command = ["metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"];
  const told = JSON.parse(execFileSync("cargo", command, { maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] }));
  const packages = new Map(told.packages.map((one) => [one.id, one]));
  const needs = new Map(told.resolve.nodes.map(({ id, deps }) => [id, deps]));
  const found = new Set();
  const walk = (id) => {
    if (found.has(id)) return;
    found.add(id);
    for (const { pkg, dep_kinds } of needs.get(id)) if (dep_kinds.some(({ kind }) => kind === null)) walk(pkg);
  };
  for (const { id, name } of told.packages) if (PROGRAMS.includes(name)) walk(id);
  return [...found]
    .filter((id) => !told.workspace_members.includes(id))
    .map((id) => {
      const { name, version, license, license_file, manifest_path } = packages.get(id);
      const licence = license ?? `see ${license_file}`;
      return { name, version, licence, texts: textsIn(dirname(manifest_path), licence) };
    });
}

function ofNpm() {
  const { packages } = JSON.parse(readFileSync("package-lock.json", "utf8"));
  return Object.entries(packages)
    .filter(([folder, { dev, optional }]) => folder && !dev && !optional)
    .map(([folder, { version, license }]) => {
      if (!existsSync(folder)) throw new Error(`${folder} isn't installed: npm ci`);
      return {
        name: folder.replace(/^.*node_modules\//, ""),
        version,
        licence: license,
        texts: textsIn(folder, license),
      };
    });
}

const read = (path) => clean(readFileSync(path, "utf8"));
/** What isn't in a lock file. */
const OWN = [
  { name: "Geist and Geist Mono (fonts)", licence: "OFL-1.1", texts: [read("web/ui/fonts/LICENSE.txt")] },
  { name: "Lucide (icons)", licence: "ISC AND MIT", texts: [read("builtin/icons/LICENSE.txt")] },
  ...readdirSync("builtin/themes")
    .filter((theme) => existsSync(`builtin/themes/${theme}/fonts/OFL.txt`))
    .map((theme) => ({
      name: `Fonts of the theme ${JSON.parse(read(`builtin/themes/${theme}/theme.json`)).title}`,
      licence: "OFL-1.1",
      texts: [read(`builtin/themes/${theme}/fonts/OFL.txt`)],
    })),
];

function whole() {
  const all = [
    ...OWN,
    ...[...ofNpm(), ...ofCargo()].sort((a, b) => (a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1)),
  ];
  const none = all.filter(({ licence }) => !licence).map(({ name }) => name);
  if (none.length > 0) throw new Error(`no licence is said for ${none.join(", ")}`);
  for (const one of all) {
    // What it has from others is no licence of its own.
    const { as, mit } = WITHOUT[one.name] ?? {};
    if (as) one.texts.push(...(all.find(({ name }) => name === as)?.texts ?? []));
    if (mit) one.texts.push(mitOf(mit));
  }
  const bare = all.filter(({ texts }) => texts.length === 0).map(({ name }) => name);
  if (bare.length > 0) throw new Error(`no licence text is there for ${bare.join(", ")}: look for it, or see WITHOUT`);
  const needless = Object.keys(WITHOUT).filter((name) => !all.some((one) => one.name === name));
  if (needless.length > 0) throw new Error(`these aren't in it any more: ${needless.join(", ")}`);
  /** The same text once, with everybody who has it. */
  const texts = new Map();
  const nameOf = ({ name, version }) => (version ? `${name} ${version}` : name);
  for (const one of all) for (const text of one.texts) texts.set(text, [...(texts.get(text) ?? []), nameOf(one)]);
  const line = "-".repeat(72);
  return [
    "What others made that is in Sidegrid, and under which licence. Their texts are below.",
    "",
    ...all.map((one) => `${nameOf(one)}: ${one.licence}`),
    ...[...texts].flatMap(([text, who]) => ["", line, who.join(", "), line, "", text]),
    "",
  ].join("\n");
}

const now = whole();
if (!process.argv.includes("--check")) writeFileSync(FILE, now);
else if (!existsSync(FILE) || readFileSync(FILE, "utf8").replaceAll("\r\n", "\n") !== now) {
  console.error(`${FILE} is not what the lock files say: node tools/licences.mjs`);
  process.exit(1);
}
