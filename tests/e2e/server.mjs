import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * The server itself, on a folder of its own and with only these sources: nothing is read of the PC that runs this. `more` goes in its
 * environment.
 */
export function ownServer(sources, more = {}) {
  // Not the scripts' helper too: the Rust tests run beside this, and use one that is built with more in it.
  execFileSync("cargo", ["build", "--quiet", "--locked", "-p", "sidegrid-server"], { stdio: "inherit" });
  const folder = mkdtempSync(join(tmpdir(), "sidegrid-e2e-"));
  mkdirSync(join(folder, "state"));
  let server;
  let port = 0;

  /** Starts it, at the same port each time, and gives its token. */
  async function start() {
    const started = spawn("target/debug/sidegrid-server", {
      env: {
        ...process.env,
        ...more,
        SIDEGRID_DATA_DIR: folder,
        SIDEGRID_PORT: String(port),
        SIDEGRID_SOURCES: sources,
      },
      stdio: ["ignore", "pipe", "ignore"],
    });
    server = started;
    const ready = await new Promise((done, failed) => {
      started.stdout.once("data", (line) => done(String(line)));
      started.once("exit", (code) => failed(new Error(`the server ended with ${code}`)));
    });
    port = JSON.parse(ready).port;
    return JSON.parse(readFileSync(join(folder, "state/run.json"), "utf8")).token;
  }

  async function kill() {
    // One that was ended has a signal and no code.
    if (!server || server.exitCode !== null || server.signalCode !== null) return;
    const ended = new Promise((done) => server.once("exit", done));
    server.kill();
    await ended;
  }

  return {
    folder,
    start,
    kill,
    /** Where a display's page is. */
    display: () => `http://127.0.0.1:${port}/`,
    studio: () => `http://studio.localhost:${port}/studio/`,
    async remove() {
      await kill();
      rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
    },
  };
}

/** As the app does each time the page is loaded or the server is another one. */
export const giveToken = (page, token) =>
  page.evaluate((detail) => window.dispatchEvent(new CustomEvent("sidegrid-token", { detail })), token);
