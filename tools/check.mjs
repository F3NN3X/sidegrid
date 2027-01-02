// The one check, here and on GitHub: types, lint, tests, build, a short browser run, the desktop app and the built-in packages.
// The web and the Rust steps don't need each other, so the two rows run side by side. Every step runs also after one
// failed. Prints a summary, and exits 1 when anything failed. `npm run check -- web`, `browser` or `rust` runs only that part: on GitHub each
// has a machine of its own. The browser run has several: `npm run check -- browser 2/4` is the second quarter of it. And so has Rust, with
// a name for each: `npm run check -- rust lint`.
import { spawn } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";

const ROWS = {
  web: [
    [
      "formats",
      "node tools/formats.mjs --check && node tools/rules.mjs && node tools/frozen.mjs && node tools/docs.mjs --check && node tools/licences.mjs --check && node tools/help.mjs --check",
    ],
    ["types", "npx tsc"],
    ["lint", "npx biome ci --error-on-warnings"],
    ["tests", "npx vitest run --dir web --reporter=dot && npx vitest run --root tools --reporter=dot"],
    ["build", "npm run build --silent"],
  ],
  browser: [["browser", "npx playwright test"]],
  rust: [
    ["rust format", "cargo fmt --all --check"],
    ["rust types", "cargo run -q --locked -p sidegrid-types -- --check"],
    ["rust lint", "cargo clippy --workspace --all-targets --locked --quiet -- -D warnings"],
    ["rust tests", "cargo test --workspace --locked --quiet"],
    ["packages", "cargo run -q --locked -p sidegrid-cli -- check builtin --strict"],
  ],
};

/**
 * The programs with tests that a crate has beside its own code. Most crates have one, tests/all.rs, which names each file: as many programs were
 * linked and run one after the other. What needs a program to itself is named in Cargo.toml.
 */
function testsIn(crate) {
  const folder = `crates/${crate}/tests`;
  if (!existsSync(folder)) return [];
  const files = readdirSync(folder).filter((file) => file.endsWith(".rs"));
  if (!files.includes("all.rs")) return files.map((file) => file.slice(0, -3));
  const names = [...readFileSync(`crates/${crate}/Cargo.toml`, "utf8").matchAll(/^\[\[test\]\]\s+name = "(.+)"/gm)].map(
    ([, name]) => name,
  );
  const all = readFileSync(`${folder}/all.rs`, "utf8");
  const forgotten = files.filter(
    (file) => file !== "all.rs" && !names.includes(file.slice(0, -3)) && !all.includes(`mod ${file.slice(0, -3)};`),
  );
  if (forgotten.length) {
    // Nothing else would say so.
    console.error(
      `These tests of ${crate} never run, as neither tests/all.rs nor Cargo.toml names them: ${forgotten.join(", ")}.`,
    );
    process.exit(1);
  }
  return names;
}
const RUST_TESTS = new Map(readdirSync("crates").map((crate) => [crate, testsIn(crate)]));

/**
 * The same steps of Rust, shared out. The tests of the server start it again and again, and take as long as all the others together, and what is
 * beside the code itself compiles longest. Each part names the whole workspace: then all are built with the same features, and use the same cache.
 */
function partsOfRust() {
  const others = [...RUST_TESTS].filter(([crate]) => crate !== "sidegrid-server").flatMap(([, names]) => names);
  // What the tests start. A run of all tests builds these by itself.
  const programs =
    "cargo build --workspace --locked --quiet --bin sidegrid-script-helper --bin sidegrid-hook --example started --example looked_at --example codex";
  const tests = (which) => [["rust tests", `${programs} && cargo test --workspace --locked --quiet${which.join(" ")}`]];
  const named = (names) => names.map((name) => `--test ${name}`);
  const [format, types, lint, , packages] = ROWS.rust;
  return {
    lint: [format, types, lint],
    units: [...tests(["", "--lib --bins"]), ["rust docs", "cargo test --workspace --locked --quiet --doc"]],
    others: [...tests(["", ...named(others)]), packages],
    server: tests(["", ...named(RUST_TESTS.get("sidegrid-server"))]),
  };
}

/**
 * The browser tests, shared out by how long each file takes on GitHub, in seconds. Playwright deals them by their number, and then one machine had five
 * minutes to do and another half a minute. What isn't named takes about 8. A number that is old only makes a part longer than it had to be.
 */
// biome-ignore format: a table
const SECONDS = {
  "picture-themes": 289, "picture": 159, "touch-setup": 142, "effects": 140, "touch": 77, "panel": 63, "themes": 59,
  "picture-command": 44, "sources": 38, "builder": 37, "packages": 34, "moves": 33, "sites": 33, "outside": 31,
  "displays": 30, "studio": 30, "shared": 29, "engine": 27, "taken": 26, "rows": 25, "widgets": 23,
  "frame-touch": 23, "settings": 22, "editors": 21, "shown-twice": 19, "connections": 18, "scripts": 17, "first-run": 17,
  "around": 16, "theme": 16, "scenes": 14, "programs": 12, "try": 12,
};
function browserFiles(part, of) {
  const files = readdirSync("tests/e2e").filter((file) => file.includes(".spec."));
  const long = (file) => SECONDS[file.split(".")[0]] ?? 8;
  const parts = Array.from({ length: of }, () => ({ files: [], seconds: 0 }));
  for (const file of files.sort((a, b) => long(b) - long(a) || a.localeCompare(b))) {
    const least = parts.reduce((a, b) => (b.seconds < a.seconds ? b : a));
    least.files.push(`tests/e2e/${file}`);
    least.seconds += long(file);
  }
  return parts[part - 1].files;
}

const [only, part] = process.argv.slice(2);
if (only && !Object.hasOwn(ROWS, only)) {
  console.error(`There is no ${only}. There are: ${Object.keys(ROWS).join(", ")}.`);
  process.exit(1);
}
if (part && only === "rust") {
  const parts = partsOfRust();
  if (!Object.hasOwn(parts, part)) {
    console.error(`Rust has no part ${part}. It has: ${Object.keys(parts).join(", ")}.`);
    process.exit(1);
  }
  ROWS.rust = parts[part];
  // Most of a test is waiting, for a server that starts or for something that must not come: more go beside each other than GitHub's machine has
  // cores. With 16 the scripts of plugins were so late that they counted as failed.
  process.env.RUST_TEST_THREADS ??= "8";
} else if (part) {
  if (only !== "browser" || !/^\d+\/\d+$/.test(part)) {
    console.error("The browser run has parts such as: browser 2/4.");
    process.exit(1);
  }
  // Half of the processor otherwise, as cargo builds beside the tests. With everything built they get all of it.
  const workers = process.env.SIDEGRID_BUILT ? " --workers=4" : "";
  ROWS.browser = [
    ["browser", `npx playwright test ${browserFiles(...part.split("/").map(Number)).join(" ")}${workers}`],
  ];
}

/** A step's output comes only when it is over, so of one that hangs this is all there is to read. */
const STILL = 5 * 60_000;

/** Runs one step and prints its output in one piece, so the two rows don't mix. */
function run([name, command]) {
  return new Promise((done) => {
    const start = Date.now();
    const output = [];
    const child = spawn(command, { shell: true, stdio: ["ignore", "pipe", "pipe"] });
    child.stdout.on("data", (part) => output.push(part));
    child.stderr.on("data", (part) => output.push(part));
    let finished = false;
    const still = setInterval(() => {
      console.log(`still running after ${Math.round((Date.now() - start) / 60_000)} min: ${name}: ${command}`);
    }, STILL);
    const finish = (ok, note = "") => {
      if (finished) return;
      finished = true;
      clearInterval(still);
      console.log(`\n== ${name}: ${command}\n${Buffer.concat(output)}${note}`);
      done({ name, ok, seconds: ((Date.now() - start) / 1000).toFixed(1) });
    };
    child.on("error", (error) => finish(false, error.message));
    child.on("close", (code) => finish(code === 0));
  });
}

async function row(steps) {
  const results = [];
  for (const step of steps) results.push(await run(step));
  return results;
}

// The browser run draws what the web steps built. SIDEGRID_BUILT says that it is all there already (tools/programs.mjs).
const build = ROWS.web.at(-1);
const alone = only === "browser" && !process.env.SIDEGRID_BUILT ? [build, ...ROWS.browser] : ROWS[only];
const rows = only ? [alone] : [[...ROWS.web, ...ROWS.browser], ROWS.rust];
const results = (await Promise.all(rows.map(row))).flat();

console.log("\nsummary");
for (const { name, ok, seconds } of results)
  console.log(`  ${ok ? "passed" : "FAILED"}  ${name.padEnd(12)} ${seconds} s`);
process.exitCode = results.every((r) => r.ok) ? 0 : 1;
