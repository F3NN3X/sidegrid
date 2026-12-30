import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { programOf } from "../../tools/programs.mjs";

/** Those that Chromium refuses above 1024 (net/base/port_util.cc). */
const UNSAFE = new Set([
  1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668, 6669, 6679, 6697, 10080,
]);

/** Opens a made-up server at a free port that a page can open too. */
export async function listen(server) {
  do {
    if (server.listening) await new Promise((done) => server.close(done));
    await new Promise((done) => server.listen(0, "127.0.0.1", done));
  } while (UNSAFE.has(server.address().port));
}

/**
 * A port that nobody has, and that nobody gets who asks for any port, as every made-up server does: Windows gives those from 49152 on, and on some
 * PCs from 1024 to 15000.
 */
export async function freePort() {
  for (;;) {
    const port = 32_000 + Math.floor(Math.random() * 16_000);
    const one = createServer();
    const isFree = await new Promise((done) => {
      one.once("error", () => done(false)).listen(port, "127.0.0.1", () => done(true));
    });
    if (!isFree) continue;
    await new Promise((done) => one.close(done));
    return port;
  }
}

/**
 * The server itself, on a folder of its own and with only these sources: nothing is read of the PC that runs this. `more` goes in its
 * environment. `at`: where a made-up site is that stands in for every service on the internet.
 */
export function ownServer(sources, more = {}, at = undefined) {
  const program = programOf(at ? "examples/stand-in" : "sidegrid-server");
  const scratch = mkdtempSync(join(tmpdir(), "sidegrid-e2e-"));
  const [folder, temp] = [join(scratch, "data"), join(scratch, "temp")];
  mkdirSync(join(folder, "state"), { recursive: true });
  mkdirSync(temp);
  let server;
  let port = 0;

  /** Starts it, at the same port each time, and gives its token. */
  async function start() {
    const started = spawn(program, {
      env: {
        ...process.env,
        // Neither a real touchscreen nor Rust Panel's settings, whatever whoever runs this has set.
        SIDEGRID_TOUCH: undefined,
        SIDEGRID_RUST_PANEL_FILE: undefined,
        ...more,
        SIDEGRID_TEST_STAND_IN: at,
        SIDEGRID_DATA_DIR: folder,
        SIDEGRID_PORT: String(port),
        SIDEGRID_SOURCES: sources,
        // It is ended in the middle of its work, so what it puts there has to go with the rest.
        TEMP: temp,
        TMP: temp,
      },
      stdio: ["ignore", "pipe", "ignore"],
    });
    server = started;
    const ready = await new Promise((done, failed) => {
      started.stdout.once("data", (line) => done(String(line)));
      started.once("exit", (code) => failed(new Error(`the server ended with ${code}`)));
    });
    const given = JSON.parse(ready).port;
    // Windows gives any free port, and Chromium opens nothing at some of them.
    if (UNSAFE.has(given)) {
      await kill();
      return start();
    }
    port = given;
    return JSON.parse(readFileSync(join(folder, "state/run.json"), "utf8")).token;
  }

  async function kill() {
    // One that was ended has a signal and no code.
    if (!server || server.exitCode !== null || server.signalCode !== null) return;
    const ended = new Promise((done) => server.once("exit", done));
    server.kill();
    await ended;
  }

  /** Where a display's page is. */
  const display = () => `http://127.0.0.1:${port}/`;

  return {
    folder,
    start,
    kill,
    pid: () => server.pid,
    display,
    /** Where the studio is, with one of its sections open. */
    studio: (section = "") => `http://studio.localhost:${port}/studio/#${section}`,
    /** Asks it in the browser of `context`, with the token. `token` gives the one of the last start. */
    api:
      (context, token) =>
      (method, path, more = {}) =>
        context.request.fetch(new URL(path, display()).href, {
          ...more,
          method,
          headers: { Authorization: `Bearer ${token()}`, ...more.headers },
        }),
    /** Saves a file over the one that is there, if one is. `request` is a page's. Throws when that is refused. */
    put: (request, token) => async (path, data) => {
      const headers = { Authorization: `Bearer ${token()}` };
      const { origin } = new URL(display());
      const etag = (await request.get(origin + path, { headers })).headers().etag;
      const which = etag ? { "If-Match": etag } : { "If-None-Match": "*" };
      const answer = await request.put(origin + path, { headers: { ...headers, ...which }, data });
      if (!answer.ok()) throw new Error(`PUT ${path}: ${answer.status()} ${await answer.text()}`);
    },
    async remove() {
      await kill();
      rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
    },
  };
}

/**
 * A file that Sidegrid saves. It moves the old one away before the new one comes, so for a moment there is none by that name, and that is
 * waited for. One that doesn't come within a second isn't there.
 */
export function savedText(...path) {
  const file = join(...path);
  for (const until = Date.now() + 1000; ; ) {
    try {
      return readFileSync(file, "utf8");
    } catch (error) {
      if (error.code !== "ENOENT" || Date.now() > until) throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 10);
    }
  }
}
export const savedDoc = (...path) => JSON.parse(savedText(...path));

/** What every document has once the server saved it. */
export const SAVED = { savedBy: JSON.parse(readFileSync("package.json", "utf8")).version };

/** As the app does each time the page is loaded or the server is another one. */
export const giveToken = (page, token) =>
  page.evaluate((detail) => window.dispatchEvent(new CustomEvent("sidegrid-token", { detail })), token);
