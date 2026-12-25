// The last step of a release (.github/workflows/release.yml): node tools/release/publish.mjs <tag> <folder>
// Puts the installer in a release of its own, and then the version in the lists that the app reads. Each of them can be done again: a
// release that is there keeps its installer, and the lists get the signature of that one and not of what was built since.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { wrongWith } from "./key.mjs";
import { addressOf, goesIn, installerOf, LISTS, listsOf, newsOf, own, REPO, THIS, versionOf } from "./names.mjs";

const [tag, folder] = process.argv.slice(2);
const version = versionOf(tag);
const work = mkdtempSync(join(tmpdir(), "release-"));
const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
const news = newsOf(readFileSync("CHANGELOG.md", "utf8"), version);

/** The files of a release, by name. Undefined when GitHub says that there is no such release. Anything else that goes wrong is an error. */
function filesOf(release) {
  own(release);
  try {
    const { assets } = JSON.parse(gh("api", `repos/${REPO}/releases/tags/${release}`));
    return new Map(assets.map(({ name, id }) => [name, id]));
  } catch (error) {
    if (String(error.stderr).includes("HTTP 404")) return undefined;
    throw error;
  }
}

/** GitHub never calls a pre-release the latest one, so all of Sidegrid's are that, also a finished version: InfoPanel Studio takes the latest
 * as its own. */
function make(release, title, notes, files) {
  own(release, files);
  const about = join(work, "notes.md");
  writeFileSync(about, notes);
  const from = [
    "--repo",
    REPO,
    "--verify-tag",
    "--prerelease",
    "--latest=false",
    "--title",
    title,
    "--notes-file",
    about,
  ];
  if (release === LISTS) from.splice(from.indexOf("--verify-tag"), 1);
  gh("release", "create", release, ...from, ...files.map((name) => join(folder, name)));
  console.log(`${release} is there`);
}

const files = [installerOf(version), `${installerOf(version)}.sig`];
const there = filesOf(tag);
if (!there) make(tag, `${THIS.name} ${version}`, news, files);
else if (!files.every((name) => there.has(name))) throw new Error(`${tag} is there without its files: delete it first`);
else gh("release", "download", tag, "--repo", REPO, "--dir", work, ...files.flatMap((name) => ["--pattern", name]));
const [installer, signed] = files.map((name) => join(there ? work : folder, name));
const signature = readFileSync(signed, "utf8").trim();
const { pubkey } = JSON.parse(readFileSync("desktop/tauri.conf.json", "utf8")).plugins.updater;
const wrong = wrongWith(readFileSync(installer), signature, pubkey, version, installerOf(version));
if (wrong) throw new Error(`no app would take the installer of ${tag}: ${wrong}`);

const list = JSON.stringify(
  {
    version,
    notes: news,
    pub_date: new Date().toISOString(),
    platforms: {
      "windows-x86_64": { url: addressOf(version), signature },
    },
  },
  null,
  2,
);
if (!filesOf(LISTS)) make(LISTS, `Which versions of ${THIS.name} 2 there are`, "Sidegrid reads these by itself.", []);
for (const name of listsOf(version)) {
  const id = filesOf(LISTS).get(name);
  const now = id && gh("api", "-H", "Accept: application/octet-stream", `repos/${REPO}/releases/assets/${id}`);
  if (!goesIn(version, now)) {
    console.log(`${name} stays: it has this version or a newer one`);
    continue;
  }
  own(LISTS, [name]);
  const file = join(work, name);
  writeFileSync(file, `${list}\n`);
  gh("release", "upload", LISTS, file, "--repo", REPO, "--clobber");
  console.log(`${name} says ${version}`);
}

const latest = JSON.parse(gh("api", `repos/${REPO}/releases/latest`)).tag_name;
if (!/^v1\./.test(latest)) throw new Error(`GitHub calls ${latest} the latest release: InfoPanel Studio would take it`);
console.log(`the latest release is still ${latest}`);
