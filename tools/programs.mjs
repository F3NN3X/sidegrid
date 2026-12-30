// The programs that the browser tests start. Each test asks for its own, and cargo builds it when the code is another one since.
//   node tools/programs.mjs            builds all of them
//   node tools/programs.mjs programs   only what is shipped, `examples` only the stand-ins. On GitHub a machine each does it for the others,
//                                      which have SIDEGRID_BUILT set and compile nothing (.github/workflows/check.yml)
//   node tools/programs.mjs pictures   only what tools/picture.mjs starts
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";

const PROGRAMS = {
  // Not the scripts' helper too: the Rust tests run beside this, and use one that is built with more in it.
  "sidegrid-server": ["-p", "sidegrid-server"],
  "sidegrid-cli": ["-p", "sidegrid-cli"],
  "examples/stand-in": ["-p", "sidegrid-server", "--example", "stand-in"],
  "examples/started": ["-p", "sidegrid-build", "--example", "started"],
  "examples/worn": ["-p", "sidegrid-formats", "--example", "worn"],
  "examples/stream-deck": [
    ...["-p", "sidegrid-sources", "--features", "sidegrid-sources/stand-in-program"],
    ...["--example", "stream-deck"],
  ],
};

const build = (what) =>
  execFileSync("cargo", ["build", "--quiet", "--locked", ...what], { stdio: ["ignore", "ignore", "inherit"] });

/** Where a program is, built as the code is now. */
export function programOf(name) {
  if (!process.env.SIDEGRID_BUILT) build(PROGRAMS[name]);
  return resolve("target/debug", name);
}

if (import.meta.main) {
  // Two builds and not five: what several of them need is then compiled once. The examples have the stand-ins in them, so they stay apart.
  const [server, cli, ...examples] = Object.values(PROGRAMS);
  const [, , only] = process.argv;
  if (!only || only === "programs") build([...server, ...cli]);
  if (!only || only === "examples") build(examples.flat());
  // Of the same crates as above, or the cache of those is of no use: another choice of crates is another choice of features.
  const crates = examples.flat().filter((word, i, all) => word !== "--example" && all[i - 1] !== "--example");
  if (only === "pictures") build([...crates, "--example", "worn"]);
}
