import { defineConfig } from "@playwright/test";

/** A port of this folder's own, so two checks in two folders never meet, nor a running app. */
let port = 0;
for (const letter of import.meta.url.toLowerCase()) port = (port * 31 + letter.charCodeAt(0)) % 9973;
const address = `http://127.0.0.1:${21_000 + port}`;

/** A short run through the built pages. */
export default defineConfig({
  testDir: "tests/e2e",
  reporter: "dot",
  // The Rust code is built beside it, and a start of the server takes long then.
  timeout: 90_000,
  // The usual 5 seconds are too short on GitHub's machine, which is about five times slower than a PC.
  expect: { timeout: 25_000 },
  use: { baseURL: address },
  webServer: { command: `npx vite preview --strictPort --port ${21_000 + port}`, url: `${address}/studio/` },
});
