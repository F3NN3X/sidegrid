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
      "node tools/formats.mjs --check && node tools/frozen.mjs && node tools/docs.mjs --check && node tools/licences.mjs --check && node tools/help.mjs --check",
    ],
    ["types", "npx tsc"],
    ["lint", "npx biome ci --error-on-warnings"],
    ["tests", "npx vitest run --dir web --reporter=dot && npx vitest run --root tools --reporter=dot"],
    ["build", "npm run build --silent"],
  ],
  browser: [["browser", "npx playwright test"]],
  rust: [
    ["rust format", "cargo fmt --all --check"],
    ["rust lint", "cargo clippy --workspace --all-targets --locked --quiet -- -D warnings"],
    ["rust tests", "cargo test --workspace --locked --quiet"],
    ["packages", "cargo run -q --locked -p sidegrid-cli -- check builtin --strict"],
  ],
};

/**
 * The tests that see a crate from outside are one program: tests/all.rs names each file. One that it doesn't name would never run, and nothing
 * else would say so.
 */
const forgotten = readdirSync("crates")
  .map((crate) => `crates/${crate}/tests`)
  .filter((folder) => existsSync(`${folder}/all.rs`))
  .flatMap((folder) => {
    const all = readFileSync(`${folder}/all.rs`, "utf8");
    const files = readdirSync(folder).filter((file) => file.endsWith(".rs") && file !== "all.rs");
    return files.filter((file) => !all.includes(`mod ${file.slice(0, -3)};`)).map((file) => `${folder}/${file}`);
  });
if (forgotten.length) {
  console.error(`These tests never run, as tests/all.rs beside them doesn't name them: ${forgotten.join(", ")}.`);
  process.exit(1);
}

/** The programs with tests that the crates have beside their own code. */
const testsIn = (crates) =>
  crates.flatMap((crate) => {
    const folder = `crates/${crate}/tests`;
    if (!existsSync(folder)) return [];
    if (existsSync(`${folder}/all.rs`)) return [` --test ${crate.replace("sidegrid-", "")}`];
    return readdirSync(folder)
      .filter((file) => file.endsWith(".rs"))
      .map((file) => ` --test ${file.slice(0, -3)}`);
  });

/**
 * The same steps of Rust, shared out. The tests of the server start it again and again, and take as long as all the others together. Each part
 * names the whole workspace: then all are built with the same features, and use the same cache.
 */
function partsOfRust() {
  const others = testsIn(readdirSync("crates").filter((crate) => crate !== "sidegrid-server"));
  // What the tests start. A run of all tests builds these by itself.
  const programs =
    "cargo build --workspace --locked --quiet --bin sidegrid-script-helper --bin sidegrid-hook --example started --example looked_at --example codex";
  const tests = (which) => [["rust tests", `${programs} && cargo test --workspace --locked --quiet${which.join("")}`]];
  const [format, lint, , packages] = ROWS.rust;
  return {
    lint: [format, lint, packages],
    others: [...tests([" --lib --bins", ...others]), ["rust docs", "cargo test --workspace --locked --quiet --doc"]],
    server: tests(testsIn(["sidegrid-server"])),
  };
}

/**
 * The browser tests, shared out by how long each file takes, in seconds. Playwright deals them by their number, and then one machine had five
 * minutes to do and another half a minute. What isn't named takes about 8. A number that is old only makes a part longer than it had to be.
 */
const SECONDS = {
  ...{
    picture: 214,
    "touch-setup": 132,
    effects: 121,
    touch: 75,
    panel: 62,
    themes: 47,
    sources: 37,
    moves: 30,
    outside: 29,
    sites: 28,
  },
  ...{
    around: 27,
    studio: 27,
    displays: 25,
    builder: 24,
    "picture-command": 23,
    engine: 22,
    taken: 21,
    "frame-touch": 19,
    rows: 19,
  },
  ...{
    packages: 17,
    settings: 17,
    connections: 15,
    shared: 14,
    scripts: 14,
    editors: 14,
    widgets: 13,
    theme: 13,
    scenes: 12,
  },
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
