import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { help } from "./tools/help.mjs";
import { icons } from "./tools/icons.mjs";
import { THIS } from "./tools/release/names.mjs";
import { shapes } from "./tools/shapes.mjs";

/** Three pages: the studio in the app, the page a display opens, and the way to the studio for another PC. What they ask goes on to the server, on its usual port. */
export default defineConfig({
  root: "web",
  plugins: [react(), icons(), shapes(), help()],
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    rolldownOptions: {
      input: { studio: "web/studio/index.html", screen: "web/screen/index.html", editor: "web/editor/index.html" },
    },
  },
  // The worker for scripts is one file, in a folder the server knows: what runs there has rules of its own (http/headers.rs).
  worker: {
    format: "es",
    plugins: () => [shapes()],
    rolldownOptions: { output: { entryFileNames: "assets/worker/[name]-[hash].js", codeSplitting: false } },
  },
  server: { host: "127.0.0.1", port: 3933, strictPort: true, proxy: { "/api": `http://127.0.0.1:${THIS.port}` } },
  // Without the server: a browser test never asks one that runs on this PC.
  preview: { host: "127.0.0.1", port: 3933, strictPort: true, proxy: {} },
});
