import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { icons } from "./tools/icons.mjs";

/** Two pages: the studio in the app, and the page a display opens. What they ask goes on to the server, on port 3932. */
export default defineConfig({
  root: "web",
  plugins: [react(), icons()],
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    rolldownOptions: { input: { studio: "web/studio/index.html", screen: "web/screen/index.html" } },
  },
  server: { host: "127.0.0.1", port: 3933, strictPort: true, proxy: { "/api": "http://127.0.0.1:3932" } },
  // Without the server: a browser test never asks one that runs on this PC.
  preview: { host: "127.0.0.1", port: 3933, strictPort: true, proxy: {} },
});
