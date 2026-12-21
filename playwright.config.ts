import { defineConfig } from "@playwright/test";

/** A short run through the built pages. Its own port, so it never meets a running app. */
export default defineConfig({
  testDir: "tests/e2e",
  reporter: "dot",
  use: { baseURL: "http://127.0.0.1:4932" },
  webServer: { command: "npx vite preview --port 4932", url: "http://127.0.0.1:4932/studio/" },
});
