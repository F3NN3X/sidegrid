// The formats are frozen: a field can't go, mean something else or need more. This holds schemas/ to how they were on that day.
//   node tools/frozen.mjs          says what a file from then could trip over now, and exits 1
//   node tools/frozen.mjs --write  adds what is new since then, so that it can't be taken back either. A release does that
// What a field means is nothing this can see. The files in tests/fixtures/frozen of sidegrid-formats are read again by each version too.
import { readFileSync, writeFileSync } from "node:fs";

const NOW = "crates/sidegrid-formats/src/generated/schema.json";
const THEN = "schemas/frozen.json";

/** What people write by hand or share, and what remotes send. */
const READ = ["Package", "Plugin", "Widget", "Theme", "Screen", "Alerts", "Answer", "WireControl", "WireControlNames"];
/** What remotes are told. */
const SAID = [
  "WireControlNow",
  "WirePair",
  "WireControlState",
  "WireControlValues",
  "WireControlLive",
  "WirePaired",
  "WireError",
];

const WORDS = new Set(["$schema", "$comment", "title", "description", "default", "examples"]);
const LOWEST = ["minimum", "exclusiveMinimum", "minLength", "minItems", "minProperties"];
const HIGHEST = ["maximum", "maxLength", "maxItems", "maxProperties"];
const HELD = new Set([
  ...["$ref", "type", "enum", "const", "anyOf", "oneOf", "properties", "required", "additionalProperties"],
  ...["propertyNames", "items", "pattern", "uniqueItems"],
  ...LOWEST,
  ...HIGHEST,
]);

/** Without the words that only people read. */
export function bare(node, isNames = false) {
  if (Array.isArray(node)) return node.map((one) => bare(one));
  if (node === null || typeof node !== "object") return node;
  const kept = Object.entries(node).filter(([key]) => isNames || !WORDS.has(key));
  return Object.fromEntries(
    kept.map(([key, value]) => [key, key === "enum" || key === "const" ? value : bare(value, key === "properties")]),
  );
}

const refOf = (node) => node.$ref?.slice("#/$defs/".length);
const listOf = (value) => (value === undefined ? undefined : [value].flat());
const wordsOf = (node) => ("const" in node ? [node.const] : node.enum);
const branchesOf = (node) => node.anyOf ?? node.oneOf;

/** Every definition that these need. */
export function reachable(defs, names) {
  const found = {};
  const walk = (node) => {
    if (node === null || typeof node !== "object") return;
    const name = Array.isArray(node) ? undefined : refOf(node);
    if (name) visit(name);
    else Object.values(node).forEach(walk);
  };
  const visit = (name) => {
    if (found[name]) return;
    if (!defs[name]) throw new Error(`there is no ${name}`);
    found[name] = defs[name];
    walk(defs[name]);
  };
  names.forEach(visit);
  return Object.fromEntries(Object.entries(found).sort(([a], [b]) => (a < b ? -1 : 1)));
}

/** What broke between the two, one line for each. `isSaid`: we write it and others read it, so nothing in it may go missing. */
export function broken(then, now, names, isSaid = false) {
  const seen = new Set();
  const found = [];

  function compare(before, after, at) {
    const pair = `${refOf(before) ?? ""}>${refOf(after) ?? ""}`;
    const [left, right] = [refOf(before), refOf(after)];
    if (left || right) {
      if (left && right) {
        if (seen.has(pair)) return [];
        seen.add(pair);
      }
      const [old, own] = [left ? then[left] : before, right ? now[right] : after];
      return own ? compare(old, own, left ?? at) : [`${at}: ${right} is gone`];
    }
    for (const key of [...Object.keys(before), ...Object.keys(after)])
      if (!HELD.has(key)) throw new Error(`${at}: tools/frozen.mjs doesn't know "${key}" of a schema`);
    const [some, others] = [branchesOf(before), branchesOf(after)];
    if (some || others) return branches(some ?? [before], others ?? [after], at);
    return [...plain(before, after, at), ...fields(before, after, at), ...inside(before, after, at)];
  }

  /** Each form that there was is still one of those there are. What is said has no form that it didn't have. */
  function branches(some, others, at) {
    const [each, among] = isSaid ? [others, some] : [some, others];
    return each.flatMap((one, index) => {
      const tries = among.map((other) => {
        // What a form that doesn't fit has looked at isn't settled by that.
        const kept = [...seen];
        const wrong = isSaid ? compare(other, one, at) : compare(one, other, at);
        if (wrong.length > 0) {
          seen.clear();
          for (const pair of kept) seen.add(pair);
        }
        return wrong;
      });
      if (tries.some((wrong) => wrong.length === 0)) return [];
      const nearest = tries.reduce((a, b) => (b.length < a.length ? b : a));
      const name = refOf(one) ? ` (${refOf(one)})` : "";
      return [`${at}: form ${index + 1}${name} ${isSaid ? "is new" : "no longer fits"}: ${nearest.join("; ")}`];
    });
  }

  function plain(before, after, at) {
    const wrong = [];
    const [types, own] = [listOf(before.type), listOf(after.type)];
    const fits = (one, all) => all.includes(one) || (one === "integer" && all.includes("number"));
    const isFit = isSaid
      ? !types || own?.every((type) => fits(type, types))
      : !own || (types ?? typesOf(wordsOf(before)))?.every((type) => fits(type, own));
    if (!isFit) wrong.push(`${at}: was ${types ?? "anything"}, is ${own ?? "anything"}`);
    const [words, ownWords] = [wordsOf(before), wordsOf(after)];
    if (words && ownWords) {
      for (const word of words)
        if (!ownWords.includes(word)) wrong.push(`${at}: the word ${JSON.stringify(word)} is gone`);
    } else if (ownWords && !isSaid) wrong.push(`${at}: only some words are left`);
    if (isSaid) return wrong;
    if (words && !ownWords) {
      for (const word of words)
        if (!isIn(word, after)) wrong.push(`${at}: the word ${JSON.stringify(word)} no longer fits`);
      return wrong;
    }
    for (const key of LOWEST)
      if (after[key] !== undefined && !(before[key] >= after[key]))
        wrong.push(`${at}: ${key} was ${before[key] ?? "not there"}, is ${after[key]}`);
    for (const key of HIGHEST)
      if (after[key] !== undefined && !(before[key] <= after[key]))
        wrong.push(`${at}: ${key} was ${before[key] ?? "not there"}, is ${after[key]}`);
    // The same, or empty: that takes all it took.
    if (after.pattern && ![before.pattern, `^$|${before.pattern}`].includes(after.pattern))
      wrong.push(`${at}: the pattern is another one`);
    if (after.uniqueItems && !before.uniqueItems) wrong.push(`${at}: the same can't be in it twice now`);
    return wrong;
  }

  function fields(before, after, at) {
    const wrong = [];
    for (const [name, field] of Object.entries(before.properties ?? {})) {
      const own = after.properties?.[name];
      if (own) wrong.push(...compare(field, own, `${at}.${name}`));
      else wrong.push(`${at}.${name} is gone`);
    }
    const [needs, needed] = isSaid ? [after, before] : [before, after];
    for (const name of needed.required ?? [])
      if (!needs.required?.includes(name))
        wrong.push(`${at}.${name} ${isSaid ? "was always there, and isn't now" : "is needed now"}`);
    return wrong;
  }

  function inside(before, after, at) {
    const wrong = [];
    for (const key of ["additionalProperties", "items", "propertyNames"]) {
      const [was, is] = [before[key], after[key]];
      if (is === undefined || is === true) {
        if (isSaid && was !== undefined && was !== true) wrong.push(`${at}: ${key} wasn't open, and is now`);
        continue;
      }
      if (typeof was === "object" && typeof is === "object") wrong.push(...compare(was, is, `${at}.${key}`));
      // An object that had no names of its own takes any, unless it says otherwise.
      else if (was !== false && !isSaid && (before.type === undefined || takes(before, key)))
        wrong.push(`${at}: ${key} was open, and isn't now`);
    }
    return wrong;
  }

  for (const name of names) found.push(...compare({ $ref: `#/$defs/${name}` }, { $ref: `#/$defs/${name}` }, name));
  return [...new Set(found)];
}

/** Whether a word is within the limits that stand where the words were listed. */
function isIn(
  word,
  {
    minimum = -Infinity,
    exclusiveMinimum = -Infinity,
    maximum = Infinity,
    minLength = 0,
    maxLength = Infinity,
    pattern = "",
  },
) {
  if (typeof word === "number") return word >= minimum && word <= maximum && word > exclusiveMinimum;
  if (typeof word !== "string") return true;
  const { length } = [...word];
  return length >= minLength && length <= maxLength && new RegExp(pattern, "u").test(word);
}

const takes = (node, key) => listOf(node.type).includes(key === "items" ? "array" : "object");
const typesOf = (words) => words && [...new Set(words.map((word) => (word === null ? "null" : typeof word)))];

const read = (file) => bare(JSON.parse(readFileSync(file, "utf8")).$defs);

if (import.meta.main) {
  const now = read(NOW);
  const then = read(THEN);
  const wrong = [...broken(then, now, READ), ...broken(then, now, SAID, true)];
  for (const line of wrong) console.error(line);
  if (wrong.length > 0) {
    console.error("The formats are frozen: a field stays, and means and needs what it did. Put a new one beside it.");
    process.exitCode = 1;
  } else if (process.argv.includes("--write")) {
    const $comment =
      "What the formats were when they were frozen, and what came since. Written by tools/frozen.mjs --write, never by hand.";
    writeFileSync(THEN, `${JSON.stringify({ $comment, $defs: reachable(now, [...READ, ...SAID]) }, null, 1)}\n`);
  }
}
