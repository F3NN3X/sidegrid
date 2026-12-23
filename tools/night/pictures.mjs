// Every built-in widget in Classic, Cyberspec and Anime with every preset: target/night/pictures, with list.txt. Fails on what that list
// calls an error, and not on what it only mentions.
//   node tools/night/pictures.mjs     after `cargo build --release -p sidegrid-cli`, which draws with the Edge of this PC
import { spawnSync } from "node:child_process";

const PACKAGES = "crates/sidegrid-formats/tests/fixtures/packages";
const themes = ["cyberspec", "anime"].flatMap((name) => ["--in", `${PACKAGES}/f3nn3x.${name}/themes/${name}`]);
const args = ["picture", "builtin", ...themes, "--out", "target/night/pictures"];
const run = spawnSync("target/release/sidegrid-cli", args, { encoding: "utf8", maxBuffer: 1 << 28 });
console.log(`${run.stdout ?? ""}${run.stderr ?? ""}`);
if (run.error) console.log(run.error.message);
const errors = (run.stdout ?? "").match(/^ERROR /gm)?.length ?? 0;
console.log(run.status === 0 && errors === 0 ? "passed  no errors" : `FAILED  ${errors} errors, exit ${run.status}`);
process.exitCode = run.status === 0 && errors === 0 ? 0 : 1;
