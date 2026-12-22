// Version 1, from the folder it is in: built into this repository's target, and run on a folder of its own. It is the app somebody uses
// every day on this PC, so its server gets no folder of a person's to look in, and what reads this PC is switched off.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { pause } from "./page.mjs";

const FIRST = ".kiosk > .grid > *";
/** Its own of the two themes that both versions wear. */
const PACKS = { anime: "f3nn3x-anime", cyberspec: "cyberspec" };
const [TARGET, DIST] = [resolve("target/1x"), resolve("target/1x-dist")];

function build(from) {
  const cargo = { cwd: join(from, "src-tauri"), env: { ...process.env, CARGO_TARGET_DIR: TARGET }, stdio: "inherit" };
  execFileSync("cargo", ["build", "--quiet", "--locked", "-p", "sidegrid-server"], cargo);
  const vite = join(from, "node_modules/vite/bin/vite.js");
  execFileSync(process.execPath, [vite, "build", "--outDir", DIST, "--emptyOutDir", "--logLevel", "error"], {
    cwd: from,
  });
}

const ask = async (address, body, more) => {
  const headers = { "content-type": "application/json", ...more };
  const answer = await fetch(address, { method: "POST", headers, body: JSON.stringify(body) });
  if (!answer.ok) throw new Error(`${address}: ${answer.status} ${await answer.text()}`);
};

/** Installs one of its sample themes, as its own tests do. */
async function install(base, from, id) {
  const folder = join(from, "tests/fixtures/packs/sample", id);
  const names = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && !/\.tsx?$/.test(entry.name))
    .map((entry) =>
      join(entry.parentPath, entry.name)
        .slice(folder.length + 1)
        .replaceAll("\\", "/"),
    );
  const files = new Map(names.map((name) => [name, readFileSync(join(folder, name))]));
  const assets = names.filter((name) => name.startsWith("assets/"));
  const pack = JSON.parse(files.get("pack.json"));
  pack.assets = assets.map((name) => ({ file: name.slice(7), bytes: files.get(name).length }));
  files.set("pack.json", Buffer.from(JSON.stringify(pack)));
  const css = files.get("pack.css");
  const data = [...files].filter(([path]) => path !== "pack.css");
  const sha256 = css && createHash("sha256").update(css).digest("hex");
  const own = { "X-Dashboard-Pack": "1" };
  const sent = data.map(([path, bytes]) => ({ path, data: bytes.toString("base64") }));
  await ask(`${base}/api/packs`, { id, files: sent, ...(css && { css: { size: css.length, sha256 } }) }, own);
  if (!css) return;
  const hash = createHash("sha256");
  for (const [path, bytes] of [...files].sort(([a], [b]) => (a < b ? -1 : 1)))
    hash.update(`${path}\0${bytes.length}\0`).update(bytes);
  await ask(`${base}/api/packs/${id}/sign`, { css: css.toString("base64"), hash: hash.digest("hex") }, own);
}

export async function startBefore(from) {
  build(from);
  const { startScratch } = await import(pathToFileURL(join(from, "tools/perf/scratch.mjs")).href);
  const nobody = mkdtempSync(join(tmpdir(), "sidegrid-1x-"));
  const folders = Object.fromEntries(["LOCALAPPDATA", "APPDATA"].map((name) => [name, join(nobody, name)]));
  for (const folder of Object.values(folders)) mkdirSync(folder);
  const off = Object.fromEntries(["MEDIA_SESSION", "DEVICE_BATTERIES", "PING", "STEAM"].map((name) => [name, "off"]));
  // A registry that isn't there: it asks nobody for news of packages.
  const away = { SIDEGRID_REGISTRY: "http://127.0.0.1:9/", SIDEGRID_REGISTRY_KEY: "none" };
  const server = { SERVER_CMD: join(TARGET, "debug/sidegrid-server.exe"), DASHBOARD_DIST: DIST };
  const running = await startScratch({ env: { ...folders, ...off, ...away, ...server } });
  const { base, dataDir } = running;
  for (const id of Object.values(PACKS)) await install(base, from, id);
  const file = join(dataDir, "config.json");
  const wear = (theme) => {
    const config = JSON.parse(readFileSync(file, "utf8"));
    for (const one of config.profiles)
      one.widgetTheme = { ...one.widgetTheme, values: { ...one.widgetTheme?.values, lookId: PACKS[theme] } };
    return ask(`${base}/api/config`, config, { "x-dashboard-config": "1" });
  };
  const worn = (page, theme) =>
    page.waitForFunction(
      (id) => {
        const cards = [...document.querySelectorAll('[data-part="card"]')];
        // One that doesn't say yet what it wears isn't there yet.
        return cards.length > 0 && cards.every((one) => one.getAttribute("data-look") === id);
      },
      PACKS[theme],
      { polling: 16 },
    );
  const page = (name) => `${base}/?kiosk=1&profile=perf-${name}`;
  return {
    addresses: { heavy: page("heavy"), light: page("light") },
    first: FIRST,
    sensors: running.dataApi,
    wear,
    worn,
    async stop() {
      running.stop();
      // It clears its folder a moment later, when Windows has let go of the files.
      await pause(1000);
      rmSync(nobody, { recursive: true, force: true, maxRetries: 5 });
    },
  };
}
