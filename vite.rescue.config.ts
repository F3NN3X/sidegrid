import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

/** The page that helps when the studio can't be shown. It goes into the app itself (desktop/build.rs), and not to the server. */
export default defineConfig({
  root: "web/rescue",
  plugins: [react()],
  build: { outDir: "../../desktop/gen/rescue", emptyOutDir: true, modulePreload: { polyfill: false } },
});
