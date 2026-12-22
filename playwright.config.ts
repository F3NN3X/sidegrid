import { defineConfig } from "@playwright/test";

/** A short run through the built pages. Its own port, so it never meets a running app. */
export default defineConfig({
  testDir: "tests/e2e",
  reporter: "dot",
  // The Rust code is built beside it, and a start of the server takes long then.
  timeout: 90_000,
  // The usual 5 seconds are too short on GitHub's machine, which is about five times slower than a PC.
  expect: { timeout: 25_000 },
  use: { baseURL: "http://127.0.0.1:4932" },
  webServer: { command: "npx vite preview --port 4932", url: "http://127.0.0.1:4932/studio/" },
});
