// A release, by hand: npm run release -- 2026.1224.1-beta, or without the word for a finished one. The numbers are the year, the month with the day, and
// which one of that day it is.
// Looks at everything first and says what it will do. It does it only with --go. There are two steps, and it knows which one is next:
//   1. The version isn't on main yet: it is written into the files, on a branch, for a pull request like any other.
//   2. It is, and main's check passed (and, for one that is no beta, the last night, also that of the plugins and the themes): the commit gets the tag, and GitHub does the rest (.github/workflows/release.yml).
// A finished version that is older than the newest beta is refused, as with a wrong year. To put an old finished one right while a newer beta
// is out, say so with --repair, both times.
import { execFileSync } from "node:child_process";
import { globSync, readFileSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { PACKAGES, wrongInFiles, wrongWithCheck, wrongWithNights } from "./gate.mjs";
import { compare, hiddenBy, isBeta, newerBeta, newsOf, numbersOf, REPO, tagOf, versionOf } from "./names.mjs";

const { values, positionals } = parseArgs({
  options: { go: { type: "boolean" }, repair: { type: "boolean" } },
  allowPositionals: true,
});
const [version] = positionals;
const git = (...args) => execFileSync("git", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
const on = (commit) => (file) => git("show", `${commit}:${file.replaceAll("\\", "/")}`);
const end = (lines) => {
  for (const line of lines) console.error(line);
  process.exit(1);
};
if (!version || positionals.length > 1) end([`npm run release -- ${numbersOf(new Date())}-beta [--go]`]);

const tag = tagOf(version);
try {
  versionOf(tag);
} catch ({ message }) {
  end([message]);
}
git("fetch", "--quiet", "origin", "main", "--tags");
const main = git("rev-parse", "origin/main");
const old = JSON.parse(on(main)("package.json")).version;
const tags = git("tag", "--list", "app-*").split("\n").filter(Boolean);
// Not with versionOf: the first betas had a 2 in front, and a new one can't.
const released = tags.map((name) => name.slice(tagOf("").length)).toSorted(compare);
if (released.includes(version)) end([`${tag} is there already. A version is released once: take the next one.`]);
const newer = hiddenBy(version, released);
if (newer) end([`${version} is older than ${newer}, which is out: nobody would get it.`]);
const beta = newerBeta(version, [...released, old]);
if (beta && !values.repair)
  end([
    `${version} is older than the beta ${beta}: whoever has that would never be offered it. Is the year right? Today's is ${numbersOf(new Date())}.`,
    "If it puts an old finished version right, say so with --repair.",
  ]);

console.log(
  `main is at ${main.slice(0, 8)}, version ${old}. Released last: ${released.at(-1) ?? "nothing of Sidegrid"}.\n`,
);
if (old === version) give();
else write();
if (!values.go) console.log("\nNothing was done. With --go it is.");

/** The second step. */
function give() {
  // Asked here too: once the tag is pushed, it is there.
  const repos = isBeta(version) ? [] : [REPO, ...PACKAGES];
  const night = repos.flatMap((repo) => wrongWithNights(repo));
  const wrong = [...wrongInFiles(version, on(main)), ...wrongWithCheck(main), ...night];
  if (wrong.length > 0) end(["It can't be released yet:", ...wrong.map((why) => `  ${why}`)]);
  for (const repo of repos) console.log(`${repo}: the last night was green.`);
  console.log(`Everything fits, and main's check passed. ${tag} is put on ${main.slice(0, 8)} and pushed.`);
  if (!isBeta(version)) console.log("It is only signed once all tests passed for this commit (stable.yml).");
  console.log("GitHub then builds, signs and publishes it, and the app finds it. What is new:\n");
  console.log(newsOf(on(main)("CHANGELOG.md"), version).replace(/^/gm, "  "));
  if (!values.go) return;
  git("tag", tag, main);
  git("push", "--quiet", "origin", `refs/tags/${tag}`);
  console.log(`\n${tag} is pushed. Follow it with: gh run watch -i 60`);
}

/** The first step. What is being made is the top part of the changelog, and gets the version as its heading. */
function write() {
  const tomorrow = numbersOf(new Date(Date.now() + 24 * 60 * 60_000));
  // One of a later day would hide all that come before it. The second of a day is 2026.1224.2.
  if (compare(version, tomorrow) > 0) end([`${version} is of a day to come. Today's is ${numbersOf(new Date())}.`]);
  if (hiddenBy(version, [old])) end([`${version} is older than ${old}, which is on main.`]);
  const branch = `release/${version}`;
  const manifests = ["desktop/Cargo.toml", ...globSync("crates/*/Cargo.toml")];
  const log = on(main)("CHANGELOG.md");
  const heading = /^## .*$/m.exec(log)?.[0] ?? "";
  if (/^## \d+\.\d+\.\d+/.test(heading)) end([`CHANGELOG.md has nothing new: "${heading}" is at the top.`]);
  if (git("status", "--porcelain")) end(["There are changes here that aren't committed."]);
  if (isBeta(old) && compare(version, old) < 0)
    console.log(`main is at the beta ${old} already: all that is in it goes into ${version} too.\n`);
  console.log(`main doesn't have ${version} yet. On a new branch ${branch}, from main:`);
  console.log(
    `  package.json, package-lock.json, Cargo.lock and ${manifests.length} Cargo.toml get version ${version}`,
  );
  console.log(`  CHANGELOG.md: "${heading}" becomes "## ${version}" with the day`);
  console.log("It is committed here and not pushed. Bring it to main, and run this once more when its check passed.");
  if (!values.go) return;
  git("switch", "--quiet", "--create", branch, main);
  const change = (file, from, to) => {
    const text = readFileSync(file, "utf8");
    const after = text.replace(from, to);
    if (after === text) throw new Error(`${file} doesn't have the version where it was expected`);
    writeFileSync(file, after);
  };
  for (const file of manifests) change(file, /^version = ".+"$/m, `version = "${version}"`);
  change("package.json", `"version": "${old}"`, `"version": "${version}"`);
  // Its own, twice at the top, and nobody else's.
  for (const _ of [1, 2]) change("package-lock.json", `"version": "${old}"`, `"version": "${version}"`);
  const day = new Date().toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });
  change("CHANGELOG.md", heading, `## ${version}, ${day}`);
  // What a finished version gave the formats can't be taken back either. What only a beta has still can.
  if (!isBeta(version)) execFileSync(process.execPath, ["tools/frozen.mjs", "--write"], { stdio: "inherit" });
  execFileSync("cargo", ["update", "--workspace", "--offline", "--quiet"], { stdio: "inherit" });
  git("commit", "--quiet", "--all", "--message", `chore: version ${version}`);
  console.log(`\n${branch} is there, with one commit.`);
}
