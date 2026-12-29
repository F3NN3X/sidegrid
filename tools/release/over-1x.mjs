// Installs InfoPanel Studio 1.4, puts the real Sidegrid over it, uninstalls that with its data, and installs 1.4 again
// (.github/workflows/over-1x.yml). Beside that, on a machine of its own: the first start where nothing of either ever was.
//   node tools/release/over-1x.mjs real    makes this checkout the real one
//   node tools/release/over-1x.mjs try     does it, with the installer that was built
//   node tools/release/over-1x.mjs empty   the same installer on an empty Windows: the first start shows, and the program goes again
//   node tools/release/over-1x.mjs beside  InfoPanel Studio 1.3, which stays installed beside it and wants the same port
//   node tools/release/over-1x.mjs logs    what Sidegrid wrote down, when one of them failed
// It installs over whatever is there and deletes data, so it only runs on a machine of GitHub's that is thrown away.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, globSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "@playwright/test";
import { BUILDS, builtOf, IS_REAL, REPO } from "./names.mjs";

if (process.env.GITHUB_ACTIONS !== "true" || process.env.RUNNER_ENVIRONMENT !== "github-hosted") {
  console.error("This only runs on a machine of GitHub's that is thrown away.");
  process.exit(1);
}

const { real, preview } = BUILDS;
const LAST = {
  tag: "v1.4.0-beta.9",
  file: "Sidegrid_1.4.0-beta.9_x64-setup.exe",
  sum: "370959a83ad6877ce3272e1584e34cab9a647ac4945386b6aac085aff33a7d81",
  port: 3922,
};
/** Windows takes this one for another program: it has another name, and folders of its own. */
const OLDER = {
  tag: "v1.3.0",
  file: "InfoPanel-Studio_1.3.0_x64-setup.exe",
  sum: "237ced72a93e763f264606eb0ca31dc6f3acfde15661fd57d05f2d48bef0895b",
  name: "InfoPanel Studio",
  program: "infopanel-studio.exe",
  data: "InfoPanel/Dashboard",
  /** What a user has in it. The rest it writes itself while it runs, such as its log. */
  made: ["made-up.txt", "config.json", "studio-prefs.json", "integrations.json"],
};
const { LOCALAPPDATA: local, APPDATA: roaming } = process.env;
const program = join(local, real.name);
const data = join(local, real.folder);
const itsRoaming = join(roaming, real.folder);
const [ours, coming] = [join(data, "v2"), join(data, "v2-coming")];
const previews = join(local, preview.folder, "v2");

const sum = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
/** Every file of a folder with its sum. What is ours in the folder of 1.x doesn't count. */
function sums(folder) {
  const names = globSync("**/*", { cwd: folder }).filter((name) => !/^v2(-coming)?(\\|$)/.test(name));
  const files = names.filter((name) => statSync(join(folder, name)).isFile());
  return Object.fromEntries(files.map((name) => [name, sum(join(folder, name))]));
}
function must(is, what) {
  if (!is) throw new Error(`this isn't so: ${what}`);
  console.log(`ok  ${what}`);
}
function same(before, after, what) {
  const names = [...new Set([...Object.keys(before), ...Object.keys(after)])];
  const others = names.filter((name) => before[name] !== after[name]);
  must(names.length > 0 && others.length === 0, `${what} is as it was (others: ${others.join(", ") || "none"})`);
}
/** An installer takes what it is given apart itself, and wants a folder at the end without quotes. */
function run(file, args) {
  const options = { argv0: `"${file}"`, windowsVerbatimArguments: true, stdio: "inherit", timeout: 240_000 };
  const { status, error } = spawnSync(file, args, options);
  must(status === 0, `${file} ${args.join(" ")} ends well (${error ?? status})`);
}
const open = () => spawn(join(program, "sidegrid.exe"), { detached: true, stdio: "ignore" }).unref();
const nothingIsInstalled = () =>
  must(!existsSync(program) && !existsSync(data) && !existsSync(itsRoaming), "nothing is installed");
async function answers(port, path = "/") {
  for (let i = 0; i < 90; i++) {
    const answer = await fetch(`http://127.0.0.1:${port}${path}`).catch(() => undefined);
    if (answer?.ok) return answer.text();
    await wait(1000);
  }
  throw new Error(`nothing answers at port ${port}`);
}
/** 1.x knows nothing of being told to quit. */
async function end(name = "sidegrid.exe") {
  spawnSync("taskkill", ["/f", "/t", "/im", name], { stdio: "inherit" });
  await wait(3000);
}

/** A folder as the preview's own server makes it, with something of the user's in it. */
async function makePreview() {
  mkdirSync(previews, { recursive: true });
  const env = { ...process.env, SIDEGRID_DATA_DIR: previews, SIDEGRID_PORT: "0", SIDEGRID_SOURCES: "clock" };
  const server = spawn("target/release/sidegrid-server.exe", { env, stdio: ["ignore", "pipe", "inherit"] });
  await new Promise((done) => server.stdout.once("data", done));
  const over = new Promise((done) => server.once("exit", done));
  server.kill();
  await over;
  mkdirSync(join(previews, "mine/made up"), { recursive: true });
  writeFileSync(join(previews, "mine/made up/a.txt"), "made up");
}

/** Beside what 1.4 made itself at its first start. */
function makeOld() {
  const own = join(data, "Dashboard");
  mkdirSync(own, { recursive: true });
  mkdirSync(itsRoaming, { recursive: true });
  if (!existsSync(join(own, "config.json"))) writeFileSync(join(own, "config.json"), '{"version":1}');
  writeFileSync(join(own, "made-up.txt"), "made up");
  writeFileSync(join(itsRoaming, "made-up.txt"), "made up");
}

/** The installer of an old version, as it was published. */
function published({ tag, file, sum: known }) {
  execFileSync("gh", ["release", "download", tag, "-R", REPO, "-p", file, "-D", "target"]);
  const old = resolve("target", file);
  must(sum(old) === known, `it is the ${tag} that was published`);
  return old;
}

async function tryIt() {
  must(IS_REAL, "this is the real one");
  nothingIsInstalled();
  const old = published(LAST);
  const { version } = JSON.parse(readFileSync("package.json", "utf8"));

  run(old, ["/S"]);
  open();
  await answers(LAST.port, "/api/health");
  await end();
  makeOld();
  await makePreview();
  const before = { local: sums(data), roaming: sums(itsRoaming), preview: sums(previews) };
  const nothingIsTouched = (when) => {
    same(before.local, sums(data), `${when}: 1.4's folder`);
    same(before.roaming, sums(itsRoaming), `${when}: 1.4's roaming folder`);
    same(before.preview, sums(previews), `${when}: the preview's folder`);
  };

  run(resolve("target/release/bundle/nsis", builtOf(version)), ["/S"]);
  nothingIsTouched("Sidegrid is installed");
  open();
  await answers(preview.port);
  must(existsSync(join(ours, "state/came.json")) && !existsSync(coming), "everything of the preview's came");
  same(sums(join(previews, "mine")), sums(join(ours, "mine")), "what the user made in it");
  run(join(program, "sidegrid.exe"), ["--quit"]);
  nothingIsTouched("Sidegrid ran");

  // The worst that can be ticked. With the last part it only comes back when it is done.
  run(join(program, "uninstall.exe"), ["/S", "/DELETEAPPDATA", `_?=${program}`]);
  must(!existsSync(join(program, "sidegrid-server.exe")), "Sidegrid's program is gone");
  must(!existsSync(ours) && !existsSync(coming), "Sidegrid's data is gone");
  nothingIsTouched("Sidegrid is uninstalled with its data");

  run(old, ["/S"]);
  nothingIsTouched("1.4 is installed again");
  open();
  const health = JSON.parse(await answers(LAST.port, "/api/health"));
  must(`v${health.version}` === LAST.tag, "1.4 runs");
  await answers(LAST.port, "/api/config");
  must(existsSync(join(data, "Dashboard/made-up.txt")), "1.4 has what it had");
  await end();
}

/** Where the pages of the app's own window can be read, only on this machine. */
const WINDOW = 9333;

/** GitHub's machines run everything as administrator. The web engine then takes no arguments from the environment, only from here. */
function letWindowBeRead() {
  const key = "HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments";
  const value = ["/v", "sidegrid.exe", "/t", "REG_SZ", "/d", `--remote-debugging-port=${WINDOW}`];
  const { status } = spawnSync("reg", ["add", key, ...value, "/f"], { stdio: "inherit" });
  must(status === 0, "the app's window may be read");
}

/** Waits until the app's window shows this. */
async function shows(what, find) {
  let browser;
  for (let i = 0; !browser && i < 60; i++) {
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${WINDOW}`).catch(() => wait(1000));
  }
  must(browser, "the app has a window");
  const isThere = (page) =>
    find(page)
      .first()
      .isVisible()
      .catch(() => false);
  let isShown = false;
  for (let i = 0; !isShown && i < 60; i++) {
    const pages = browser.contexts().flatMap((context) => context.pages());
    isShown = (await Promise.all(pages.map(isThere))).includes(true);
    if (!isShown) await wait(1000);
  }
  // Only the connection to it.
  await browser.close();
  must(isShown, `the window shows ${what}`);
}
const showsFirstStart = () => shows("the first start", (page) => page.getByRole("heading", { name: /1 of 5: / }));

async function tryEmpty() {
  must(IS_REAL, "this is the real one");
  nothingIsInstalled();
  must(!existsSync(join(local, preview.folder)), "the preview never was here");
  const { version } = JSON.parse(readFileSync("package.json", "utf8"));

  run(resolve("target/release/bundle/nsis", builtOf(version)), ["/S"]);
  must(existsSync(join(program, "sidegrid-server.exe")), "Sidegrid is installed");
  must(!existsSync(ours), "it made nothing before its first start");
  letWindowBeRead();
  open();
  must((await answers(real.port)).length > 0, "/ answers");
  await showsFirstStart();
  run(join(program, "sidegrid.exe"), ["--quit"]);
  must(!(await fetch(`http://127.0.0.1:${real.port}/`).catch(() => undefined)), "nothing answers any more");

  // With the box for the data left empty.
  run(join(program, "uninstall.exe"), ["/S", `_?=${program}`]);
  const left = globSync("**/*.exe", { cwd: program }).filter((name) => name !== "uninstall.exe");
  must(left.length === 0, `Sidegrid's programs are gone (left: ${left.join(", ") || "none"})`);
  must(existsSync(join(ours, "state")), "what the user made stays");
}

/** InfoPanel Studio 1.3 stays installed, and only one of the two can have the port. */
async function tryBeside() {
  must(IS_REAL, "this is the real one");
  nothingIsInstalled();
  const { version } = JSON.parse(readFileSync("package.json", "utf8"));
  const itsProgram = join(local, OLDER.name, OLDER.program);
  const itsData = join(local, OLDER.data);
  const openIt = () => spawn(itsProgram, { detached: true, stdio: "ignore" }).unref();
  const isIts = async (when) => {
    const health = JSON.parse(await answers(LAST.port, "/api/health"));
    must(`v${health.version}` === OLDER.tag, `${when}: InfoPanel Studio 1.3 answers`);
  };

  run(published(OLDER), ["/S"]);
  openIt();
  await isIts("it was opened");
  // Its window saves the settings some time after the first start.
  const config = join(itsData, "config.json");
  let [last, still] = ["", 0];
  for (let i = 0; still < 10 && i < 120; i++) {
    await wait(1000);
    const now = existsSync(config) ? sum(config) : "";
    still = now && now === last ? still + 1 : 0;
    last = now;
  }
  must(still === 10, "InfoPanel Studio 1.3 has saved its settings");
  writeFileSync(join(itsData, "made-up.txt"), "made up");
  await end(OLDER.program);
  const madeOf = (all) => Object.fromEntries(Object.entries(all).filter(([name]) => OLDER.made.includes(name)));
  const first = sums(itsData);

  run(resolve("target/release/bundle/nsis", builtOf(version)), ["/S"]);
  must(existsSync(itsProgram), "InfoPanel Studio 1.3 is still installed");
  same(first, sums(itsData), "Sidegrid is installed: what InfoPanel Studio 1.3 has");
  openIt();
  await isIts("it was opened again");
  letWindowBeRead();
  open();
  await shows("that the port is taken", (page) => page.getByText("Port in use by another app"));
  await isIts("Sidegrid was opened beside it");
  run(join(program, "sidegrid.exe"), ["--quit"]);

  // As Help says: quit the old one, then open Sidegrid.
  await end(OLDER.program);
  const before = sums(itsData);
  same(madeOf(first), madeOf(before), "both ran: what a user has in InfoPanel Studio 1.3");
  open();
  await showsFirstStart();
  run(join(program, "sidegrid.exe"), ["--quit"]);
  run(join(program, "uninstall.exe"), ["/S", "/DELETEAPPDATA", `_?=${program}`]);
  must(!existsSync(ours), "Sidegrid's data is gone");
  same(before, sums(itsData), "Sidegrid is gone: what InfoPanel Studio 1.3 has");
  openIt();
  await isIts("Sidegrid is gone");
  await end(OLDER.program);
}

const [what] = process.argv.slice(2);
if (what === "real") {
  const file = "crates/sidegrid-build/app.json";
  writeFileSync(file, readFileSync(file, "utf8").replace('"is": "preview"', '"is": "real"'));
} else if (what === "try") await tryIt();
else if (what === "empty") await tryEmpty();
else if (what === "beside") await tryBeside();
else if (what === "logs") {
  for (const file of globSync("logs/**/*.log", { cwd: ours })) console.log(readFileSync(join(ours, file), "utf8"));
  const windows = "Get-Process sidegrid*, msedgewebview2 -ErrorAction Ignore | Format-Table Id, Name, MainWindowTitle";
  spawnSync("powershell", ["-NoProfile", "-Command", windows], { stdio: "inherit" });
} else process.exitCode = 1;
