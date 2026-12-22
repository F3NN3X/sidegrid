// The list of Google's fonts that comes with the app, so that looking for one asks nobody: node tools/fonts.mjs
// Run by hand when the list should be newer. It asks fonts.google.com once, and writes google_fonts.txt: a line for each font, the
// ones that most people use first, as `name|kind|weights|scripts`. The weights are in hundreds, and a script is a letter: see `# scripts`.
import { writeFileSync } from "node:fs";

const FROM = "https://fonts.google.com/metadata/fonts";
const TO = "crates/sidegrid-server/src/google_fonts.txt";
const KINDS = { "Sans Serif": "s", Serif: "r", Display: "d", Handwriting: "h", Monospace: "m" };
/** What only says that there is more of another one. */
const NONE = new Set(["menu", "latin-ext", "cyrillic-ext", "greek-ext", "symbols", "symbols2", "math", "emoji"]);
/** So many fonts have to have a script for it to be in the list. */
const FEW = 10;

const answer = await fetch(FROM, { headers: { "user-agent": "Sidegrid" } });
if (!answer.ok) throw new Error(`Google says ${answer.status}`);
const all = JSON.parse((await answer.text()).replace(/^\)\]\}'/, "")).familyMetadataList;

const weightsOf = ({ fonts }) => [1, 2, 3, 4, 5, 6, 7, 8, 9].filter((n) => Object.hasOwn(fonts, `${n}00`));
// One in colours has none of the theme's, and one that only leans has nothing to begin with.
const good = all
  .filter((one) => one.isOpenSource && !one.colorCapabilities?.length && !one.subsets.includes("emoji"))
  .filter((one) => KINDS[one.category] && weightsOf(one).length > 0 && /^[A-Za-z0-9 ]+$/.test(one.family))
  .sort((a, b) => a.popularity - b.popularity);

const count = new Map();
for (const { subsets } of good) for (const one of subsets) count.set(one, (count.get(one) ?? 0) + 1);
const scripts = [...count]
  .filter(([name, fonts]) => fonts >= FEW && !NONE.has(name))
  .sort((a, b) => b[1] - a[1])
  .map(([name]) => name);
const letter = (name) => String.fromCharCode(97 + scripts.indexOf(name));
if (scripts.length > 26) throw new Error("There are more scripts than letters.");

const lines = good.map((one) => {
  const own = one.subsets.filter((name) => scripts.includes(name)).map(letter);
  return `${one.family}|${KINDS[one.category]}|${weightsOf(one).join("")}|${own.sort().join("")}`;
});
writeFileSync(TO, `# scripts ${scripts.join(" ")}\n${lines.join("\n")}\n`);
console.log(`${lines.length} of ${all.length} fonts, ${scripts.length} scripts: ${TO}`);
