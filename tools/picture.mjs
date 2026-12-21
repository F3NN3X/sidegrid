// Builds web/picture, the page that draws widgets with made-up values, into a folder. It is in no installer, so the pages' own build
// leaves it out.
import react from "@vitejs/plugin-react";
import { build } from "vite";
import { icons } from "./icons.mjs";

export const buildPicture = (outDir) =>
  build({
    configFile: false,
    root: "web",
    logLevel: "warn",
    plugins: [react(), icons()],
    build: { outDir, emptyOutDir: true, rolldownOptions: { input: "web/picture/index.html" } },
  });
