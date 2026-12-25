// Installs InfoPanel Studio 1.4, puts the real Sidegrid over it, uninstalls that with its data, and installs 1.4 again
// (.github/workflows/over-1x.yml).
//   node tools/release/over-1x.mjs real    makes this checkout the real one
//   node tools/release/over-1x.mjs try     does it, with the installer that was built
//   node tools/release/over-1x.mjs logs    what Sidegrid wrote down, when that failed
// It installs over whatever is there and deletes data, so it only runs on a machine of GitHub's that is thrown away.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, globSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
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
async function answers(port, path = "/") {
  for (let i = 0; i < 90; i++) {
    const answer = await fetch(`http://127.0.0.1:${port}${path}`).catch(() => undefined);
    if (answer?.ok) return answer.text();
    await wait(1000);
  }
  throw new Error(`nothing answers at port ${port}`);
}
/** 1.x knows nothing of being told to quit. */
async function end() {
  spawnSync("taskkill", ["/f", "/t", "/im", "sidegrid.exe"], { stdio: "inherit" });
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

async function tryIt() {
  must(IS_REAL, "this is the real one");
  must(!existsSync(program) && !existsSync(data) && !existsSync(itsRoaming), "nothing is installed");
  execFileSync("gh", ["release", "download", LAST.tag, "-R", REPO, "-p", LAST.file, "-D", "target"]);
  const old = resolve("target", LAST.file);
  must(sum(old) === LAST.sum, "it is the 1.4 that was published");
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

const [what] = process.argv.slice(2);
if (what === "real") {
  const file = "crates/sidegrid-build/app.json";
  writeFileSync(file, readFileSync(file, "utf8").replace('"is": "preview"', '"is": "real"'));
} else if (what === "try") await tryIt();
else if (what === "logs")
  for (const file of globSync("logs/**/*.log", { cwd: ours })) console.log(readFileSync(join(ours, file), "utf8"));
else process.exitCode = 1;
