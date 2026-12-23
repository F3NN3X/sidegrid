// What a release of 2.0 is called, and what it may touch. 1.x is in the same repository, and its app reads two lists of its own: whatever
// GitHub calls the latest release, and the release `updater-beta`, both for a file `latest.json`. Everything here that writes to GitHub
// asks `own` first, and that knows only the names of 2.0. The preview and the real one have each their own list and installer:
// crates/sidegrid-build/app.json says which of them is built.
//   node tools/release/names.mjs built|installer <version>    how the bundler calls the installer, and how a release does
import { readFileSync } from "node:fs";

export const REPO = "F3NN3X/sidegrid";
const { is, builds } = JSON.parse(
  readFileSync(new URL("../../crates/sidegrid-build/app.json", import.meta.url), "utf8"),
);
export const BUILDS = builds;
/** The one that is built. */
export const THIS = builds[is];
export const IS_REAL = is === "real";
/** The release that holds the lists. The app asks for them by this name (desktop/src/releases.rs). */
export const LISTS = THIS.lists;
const TAG = /^app-(2\.\d+\.\d+(?:-(?:alpha|beta)\.\d+)?)$/;
const LIST = /^(stable|beta)\.json$/;

export const tagOf = (version) => `app-${version}`;
/** GitHub makes dots of spaces, so there are none. */
export const installerOf = (version) => `${THIS.installer}_${version}_x64-setup.exe`;
/** The bundler makes it of the program's name. */
export const builtOf = (version) => `${THIS.name}_${version}_x64-setup.exe`;
export const addressOf = (version) =>
  `https://github.com/${REPO}/releases/download/${tagOf(version)}/${installerOf(version)}`;

/** The version of a tag. An error for one that isn't 2.0's. */
export function versionOf(tag) {
  const version = TAG.exec(tag)?.[1];
  if (!version) throw new Error(`${tag} is no tag of 2.0: that is app-2.0.0 or app-2.0.0-beta.1`);
  return version;
}

/** Throws for a release, or a file in it, that isn't 2.0's. */
export function own(tag, files = []) {
  const allowed = tag === LISTS ? (name) => LIST.test(name) : of(versionOf(tag));
  const other = files.find((name) => !allowed(name));
  if (other) throw new Error(`${other} is no file of ${tag}`);
}
const of = (version) => (name) => [installerOf(version), `${installerOf(version)}.sig`].includes(name);

export const isBeta = (version) => version.includes("-");

/** As numbers and words that can be compared: a beta comes before what it is a beta of. */
function parts(version) {
  const found = /^(\d+)\.(\d+)\.(\d+)(?:-([a-z]+)\.(\d+))?$/.exec(version);
  if (!found) throw new Error(`${version} is no version`);
  const [, major, minor, patch, word, number] = found;
  return [Number(major), Number(minor), Number(patch), word ?? "~", Number(number ?? 0)];
}

/** Below zero when `a` is the older one. */
export function compare(a, b) {
  const [x, y] = [parts(a), parts(b)];
  const at = x.findIndex((part, i) => part !== y[i]);
  if (at < 0) return 0;
  return x[at] < y[at] ? -1 : 1;
}

/** The lists a version goes into. Whoever takes betas gets the finished ones too. */
export const listsOf = (version) => (isBeta(version) ? ["beta.json"] : ["stable.json", "beta.json"]);

/** One of these versions that is newer and goes into each list of this one, so that nobody would get this one. A newer beta is in nobody's way
 * who takes only the finished ones. */
export const hiddenBy = (version, others) =>
  others.filter((other) => isBeta(version) || !isBeta(other)).find((other) => compare(version, other) < 0);

/**
 * Whether a list gets this version. `now` is what is in it: its text, or undefined when GitHub said that there is no such file. What can't
 * be read is an error and not a list that is missing: a list never goes backwards.
 */
export function goesIn(version, now) {
  if (now === undefined) return true;
  let has;
  try {
    has = JSON.parse(now).version;
    parts(has);
  } catch {
    throw new Error("the list that is there can't be read, so nothing is put in its place");
  }
  return compare(version, has) > 0;
}

/** The part of the changelog that is about a version, without its heading. Empty when there is none. */
export function newsOf(changelog, version) {
  const all = changelog.replaceAll("\r\n", "\n").split(/^## /m).slice(1);
  const part = all.find((one) => one.split(/[\s,]/, 1)[0] === version);
  return part ? part.slice(part.indexOf("\n")).trim() : "";
}

if (import.meta.main) {
  const [what, version] = process.argv.slice(2);
  const known = { built: builtOf, installer: installerOf };
  versionOf(tagOf(version));
  console.log(known[what](version));
}
