// Every built-in widget in the built-in themes, Cyberspec and Anime, with every preset: target/night/pictures, with list.txt. Fails on what that list
// calls an error, and not on what it only mentions.
//   node tools/night/pictures.mjs     after `cargo build --release -p sidegrid-cli`, which draws with the Edge of this PC
import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";

const PACKAGES = "crates/sidegrid-formats/tests/fixtures/packages";
// Classic is drawn anyway.
const builtin = readdirSync("builtin/themes").filter((name) => name !== "classic");
const themes = [
  ...builtin.map((name) => `builtin/themes/${name}`),
  ...["cyberspec", "anime"].map((name) => `${PACKAGES}/f3nn3x.${name}/themes/${name}`),
].flatMap((folder) => ["--in", folder]);
const args = ["picture", "builtin", ...themes, "--out", "target/night/pictures"];
const run = spawnSync("target/release/sidegrid-cli", args, { encoding: "utf8", maxBuffer: 1 << 28 });
console.log(`${run.stdout ?? ""}${run.stderr ?? ""}`);
if (run.error) console.log(run.error.message);
const errors = (run.stdout ?? "").match(/^ERROR /gm)?.length ?? 0;
console.log(run.status === 0 && errors === 0 ? "passed  no errors" : `FAILED  ${errors} errors, exit ${run.status}`);
process.exitCode = run.status === 0 && errors === 0 ? 0 : 1;
