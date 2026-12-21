// The one check, here and on GitHub: types, lint, tests, build, a short browser run and the desktop app.
// Runs every step also after one failed, prints a summary, and exits 1 when anything failed.
import { spawnSync } from "node:child_process";

const STEPS = [
  ["types", "npx tsc"],
  ["lint", "npx biome ci --error-on-warnings"],
  ["tests", "npx vitest run --passWithNoTests --dir web --reporter=dot"],
  ["build", "npm run build --silent"],
  ["browser", "npx playwright test"],
  ["rust format", "cargo fmt --all --check"],
  ["rust lint", "cargo clippy --workspace --all-targets --locked --quiet -- -D warnings"],
  ["rust tests", "cargo test --workspace --locked --quiet"],
];

const results = STEPS.map(([name, command]) => {
  console.log(`\n== ${name}: ${command}`);
  const start = Date.now();
  const { status } = spawnSync(command, { shell: true, stdio: "inherit" });
  return { name, ok: status === 0, seconds: ((Date.now() - start) / 1000).toFixed(1) };
});

console.log("\nsummary");
for (const { name, ok, seconds } of results)
  console.log(`  ${ok ? "passed" : "FAILED"}  ${name.padEnd(12)} ${seconds} s`);
process.exitCode = results.every((r) => r.ok) ? 0 : 1;
