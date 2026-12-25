// The one check, here and on GitHub: types, lint, tests, build, a short browser run, the desktop app and the built-in packages.
// The web and the Rust steps don't need each other, so the two rows run side by side. Every step runs also after one
// failed. Prints a summary, and exits 1 when anything failed. `npm run check -- web`, `browser` or `rust` runs only that part: on GitHub each
// has a machine of its own. The browser run has several: `npm run check -- browser 2/4` is the second quarter of it. And so has Rust, with
// a name for each: `npm run check -- rust lint`.
import { spawn } from "node:child_process";
import { readdirSync } from "node:fs";

const ROWS = {
  web: [
    [
      "formats",
      "node tools/formats.mjs --check && node tools/docs.mjs --check && node tools/licences.mjs --check && node tools/help.mjs --check",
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

/** The same steps of Rust, shared out. The server's tests take longer than all the others, so its files with tests are dealt in two. */
function partsOfRust() {
  const files = readdirSync("crates/sidegrid-server/tests").filter((file) => file.endsWith(".rs"));
  const half = (which) => files.filter((_, at) => at % 2 === which).map((file) => ` --test ${file.slice(0, -3)}`);
  // What the server's tests start. A test run of all packages builds these by itself.
  const needs =
    "cargo build --locked --quiet -p sidegrid-server -p sidegrid-scripts -p sidegrid-agent -p sidegrid-formats --bins --example started --example looked_at";
  const server = "cargo test -p sidegrid-server --locked --quiet";
  const [format, lint, , packages] = ROWS.rust;
  return {
    lint: [format, lint, packages],
    others: [["rust tests", "cargo test --workspace --exclude sidegrid-server --locked --quiet"]],
    "server-1": [["rust tests", `${needs} && ${server}${half(0).join("")}`]],
    "server-2": [["rust tests", `${needs} && ${server} --lib --bins${half(1).join("")}`]],
  };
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
  ROWS.browser = [["browser", `npx playwright test --shard=${part}`]];
}

/** Runs one step and prints its output in one piece, so the two rows don't mix. */
function run([name, command]) {
  return new Promise((done) => {
    const start = Date.now();
    const output = [];
    const child = spawn(command, { shell: true, stdio: ["ignore", "pipe", "pipe"] });
    child.stdout.on("data", (part) => output.push(part));
    child.stderr.on("data", (part) => output.push(part));
    let finished = false;
    const finish = (ok, note = "") => {
      if (finished) return;
      finished = true;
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

// The browser run draws what the web steps built.
const build = ROWS.web.at(-1);
const alone = only === "browser" ? [build, ...ROWS.browser] : ROWS[only];
const rows = only ? [alone] : [[...ROWS.web, ...ROWS.browser], ROWS.rust];
const results = (await Promise.all(rows.map(row))).flat();

console.log("\nsummary");
for (const { name, ok, seconds } of results)
  console.log(`  ${ok ? "passed" : "FAILED"}  ${name.padEnd(12)} ${seconds} s`);
process.exitCode = results.every((r) => r.ok) ? 0 : 1;
