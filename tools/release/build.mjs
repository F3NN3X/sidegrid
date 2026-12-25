// The app as it is shipped, with its installer: npm run app:build
// On GitHub it is built in halves, each on a machine of its own: `build.mjs helpers` makes the server and the other programs that lie beside
// the app, `build.mjs app` the app alone, and `build.mjs bundle` the installer of what the two made.
// The names come from crates/sidegrid-build/app.json, so the bundler is told the same as the programs are compiled with.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { THIS } from "./names.mjs";

const { name: productName, program: mainBinaryName, folder: identifier } = THIS;
const names = JSON.stringify({ productName, mainBinaryName, identifier });
const read = (file) => JSON.parse(readFileSync(file, "utf8"));
const run = (command, args, options) => spawnSync(command, args, { stdio: "inherit", ...options }).status ?? 1;
const tauri = (command, ...more) =>
  run(process.execPath, [
    "node_modules/@tauri-apps/cli/tauri.js",
    command,
    "--config",
    "desktop/tauri.release.json",
    "--config",
    names,
    ...more,
  ]);

/** What Tauri runs before it compiles the app. */
const helpers = () => run(read("desktop/tauri.conf.json").build.beforeBuildCommand, [], { shell: true });

/** The app without what lies beside it. Its build looks whether those files are there, so they are, empty, for as long as it takes. */
function app() {
  const beside = Object.keys(read("desktop/tauri.release.json").bundle.resources).map((file) => join("desktop", file));
  const missing = beside.filter((file) => !existsSync(file));
  mkdirSync("target/release", { recursive: true });
  for (const file of missing) writeFileSync(file, "");
  const alone = JSON.stringify({ build: { beforeBuildCommand: "npm run build" } });
  const status = tauri("build", "--no-bundle", "--config", alone);
  for (const file of missing) rmSync(file);
  return status;
}

const [command = "build", ...more] = process.argv.slice(2);
console.log(`This is ${productName}.`);
process.exitCode = command === "helpers" ? helpers() : command === "app" ? app() : tauri(command, ...more);
