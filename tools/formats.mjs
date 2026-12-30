// Turns schemas/ into the two files the rest of the app reads: one bundle for the checker and the
// Rust types, and the TypeScript types. Both are generated and never edited.
//   node tools/formats.mjs          writes them
//   node tools/formats.mjs --check  writes nothing, exits 1 when one is out of date
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, posix, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { compile } from "json-schema-to-typescript";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const schemasDir = join(root, "schemas");
const BUNDLE = "crates/sidegrid-formats/src/generated/schema.json";
const RUST = "crates/sidegrid-formats/src/generated/rust.json";
const TYPES = "web/formats/types.ts";
const BANNER = "Generated from schemas/ by tools/formats.mjs. Generated, never edited.";

const pascal = (name) =>
  name
    .split(/[^a-zA-Z0-9]+/)
    .filter(Boolean)
    .map((w) => w[0].toUpperCase() + w.slice(1))
    .join("");

function schemaFiles(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .flatMap((e) =>
      e.isDirectory()
        ? schemaFiles(join(dir, e.name))
        : e.name.endsWith(".schema.json")
          ? [relative(schemasDir, join(dir, e.name)).replaceAll("\\", "/")]
          : [],
    );
}

const files = schemaFiles(schemasDir);
const sources = Object.fromEntries(files.map((f) => [f, JSON.parse(readFileSync(join(schemasDir, f), "utf8"))]));
const titleOf = Object.fromEntries(files.map((f) => [f, sources[f].title]));

for (const f of files) if (!titleOf[f]) throw new Error(`schemas/${f} has no title`);

// A reference by file name becomes one by title, a local $defs one gets its owner's title in front.
function rewrite(node, file) {
  if (Array.isArray(node)) return node.map((n) => rewrite(n, file));
  if (node === null || typeof node !== "object") return node;
  return Object.fromEntries(
    Object.entries(node).map(([k, v]) => {
      if (k !== "$ref") return [k, rewrite(v, file)];
      if (v.startsWith("#/$defs/")) return [k, `#/$defs/${titleOf[file]}${pascal(v.slice(8))}`];
      const target = posix.normalize(posix.join(posix.dirname(file), v));
      if (!titleOf[target]) throw new Error(`schemas/${file} refers to ${v}, which is no schema`);
      return [k, `#/$defs/${titleOf[target]}`];
    }),
  );
}

const defs = {};
for (const file of files) {
  const { $schema: _, $defs: local = {}, ...schema } = rewrite(sources[file], file);
  defs[titleOf[file]] = schema;
  for (const [name, def] of Object.entries(local)) defs[`${titleOf[file]}${pascal(name)}`] = def;
}

// The type generators don't understand allOf with unevaluatedProperties, so an element becomes one closed object.
function flatten(schema) {
  const parts = schema.allOf.map((p) => defs[p.$ref.slice(8)]);
  const { allOf: _, unevaluatedProperties: __, ...rest } = schema;
  const properties = Object.assign({}, ...parts.map((p) => p.properties), schema.properties);
  const required = [...parts.flatMap((p) => p.required ?? []), ...(schema.required ?? [])];
  return {
    ...rest,
    properties,
    ...(required.length ? { required } : {}),
    additionalProperties: false,
  };
}

for (const title of Object.keys(defs)) {
  const s = defs[title];
  if (s.allOf && s.unevaluatedProperties === false) defs[title] = flatten(s);
}

const sorted = Object.fromEntries(
  Object.keys(defs)
    .sort()
    .map((k) => [k, defs[k]]),
);
const bundle = {
  $schema: "https://json-schema.org/draft/2020-12/schema",
  $comment: BANNER,
  $defs: sorted,
};

// What the Rust generator takes: the same bundle, with every anyOf a oneOf (it would flatten an anyOf into one struct),
// no defaults (it would write them into a file that left them out) and names given where two types would share one.
const forRust = (node, properties = false) =>
  Array.isArray(node)
    ? node.map((n) => forRust(n))
    : node && typeof node === "object"
      ? Object.fromEntries(
          Object.entries(node)
            .filter(([k]) => properties || k !== "default")
            .map(([k, v]) => [k === "anyOf" ? "oneOf" : k, forRust(v, k === "properties" && !properties)]),
        )
      : node;
const rust = forRust(bundle);
// A nullable definition keeps its object in a definition of its own, or the two come out under one name.
for (const def of Object.values(rust.$defs)) {
  if (!def.oneOf?.some((b) => b.type === "null")) continue;
  def.oneOf = def.oneOf.map((branch) => {
    if (branch.type !== "object" || !branch.title || rust.$defs[branch.title]) return branch;
    rust.$defs[branch.title] = branch;
    return { $ref: `#/$defs/${branch.title}` };
  });
}
rust.$defs = Object.fromEntries(
  Object.keys(rust.$defs)
    .sort()
    .map((k) => [k, rust.$defs[k]]),
);
rust.$defs.Text.properties.style.title = "TextKind";
// An empty list of ornaments takes away those a box would have from another style, so it is written as it was.
rust.$defs.Box.properties.decor.type = ["array", "null"];

// A $ref with a description beside it would come out as a copy of the type, so the TypeScript gets bare references.
function bare(node) {
  if (Array.isArray(node)) return node.map(bare);
  if (node === null || typeof node !== "object") return node;
  if (node.$ref) return { $ref: node.$ref };
  return Object.fromEntries(Object.entries(node).map(([k, v]) => [k, bare(v)]));
}

const typesSource = await compile({ ...bare(bundle), title: "Formats", type: "object", properties: {} }, "Formats", {
  bannerComment: `/* ${BANNER} */`,
  additionalProperties: false,
  unreachableDefinitions: true,
  format: true,
  style: { printWidth: 120 },
});

const outputs = {
  [BUNDLE]: `${JSON.stringify(bundle, null, 2)}\n`,
  [RUST]: `${JSON.stringify(rust, null, 2)}\n`,
  [TYPES]: typesSource.replaceAll("\r\n", "\n"),
};

if (process.argv.includes("--check")) {
  const stale = Object.entries(outputs).filter(([file, text]) => {
    const path = join(root, file);
    return !existsSync(path) || readFileSync(path, "utf8").replaceAll("\r\n", "\n") !== text;
  });
  for (const [file] of stale) console.error(`${file} is out of date. Fix: node tools/formats.mjs`);
  process.exit(stale.length ? 1 : 0);
}

for (const [file, text] of Object.entries(outputs)) {
  const path = join(root, file);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
  console.log(`wrote ${file}`);
}
// And from the one for Rust its types. Whether those are up to date is asked with the other checks of Rust (tools/check.mjs).
execFileSync("cargo", ["run", "--quiet", "--locked", "-p", "sidegrid-types"], { cwd: root, stdio: "inherit" });
