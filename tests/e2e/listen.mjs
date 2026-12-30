// Made-up servers and ports. Apart from server.mjs, as a test that needs no more than this has no need of our programs (tools/check.mjs).
import { createServer } from "node:net";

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

export async function freePort() {
  const any = createServer();
  await listen(any);
  const { port } = any.address();
  await new Promise((done) => any.close(done));
  return port;
}
