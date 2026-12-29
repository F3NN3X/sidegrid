// The rules of the format for what a widget's script answers, as data: the elements and all they are made of, without the words that explain
// them. `import shapes from "virtual:shapes"` gives them by name. The checker holds a file to the same ones.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const BUNDLE = fileURLToPath(new URL("../crates/sidegrid-formats/src/generated/schema.json", import.meta.url));
const ID = "virtual:shapes";
const ROOTS = ["Element", "Actions", "ColorRole"];

/** What web/engine/scripts/shape.ts holds an answer to. With a rule it doesn't know, something could get past it. */
const KNOWN =
  `$ref type enum const pattern minLength maxLength minimum maximum properties required additionalProperties propertyNames
  minProperties items minItems maxItems anyOf oneOf`.split(/\s+/);

function plain(schema, where) {
  if (Array.isArray(schema)) return schema.map((one) => plain(one, where));
  if (schema === null || typeof schema !== "object") return schema;
  const kept = Object.entries(schema).filter(([key]) => !["title", "description", "default"].includes(key));
  return Object.fromEntries(
    kept.map(([key, value]) => {
      if (!KNOWN.includes(key))
        throw new Error(`${where} has the rule "${key}", which web/engine/scripts/shape.ts lacks`);
      if (key === "$ref") return [key, value.replace("#/$defs/", "")];
      if (key !== "properties") return [key, plain(value, where)];
      return [key, Object.fromEntries(Object.entries(value).map(([name, one]) => [name, plain(one, where)]))];
    }),
  );
}

/** What only a file can have: a shared part is filled in where that is read, and what a script answers never is. */
const IN_FILES = ["PieceElement"];
const without = (shape) =>
  Object.fromEntries(
    Object.entries(shape).map(([key, value]) => [
      key,
      key === "anyOf" || key === "oneOf" ? value.filter((one) => !IN_FILES.includes(one.$ref)) : value,
    ]),
  );

function read() {
  const { $defs } = JSON.parse(readFileSync(BUNDLE, "utf8"));
  const found = {};
  const take = (name) => {
    if (found[name]) return;
    found[name] = without(plain($defs[name], name));
    for (const [, next] of JSON.stringify(found[name]).matchAll(/"\$ref":"([^"]+)"/g)) take(next);
  };
  ROOTS.forEach(take);
  return found;
}

export const shapes = () => ({
  name: "sidegrid-shapes",
  resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
  load: (id) => (id === `\0${ID}` ? `export default ${JSON.stringify(read())}` : undefined),
});
