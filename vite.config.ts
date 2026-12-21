import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

/** Two pages: the studio in the app, and the page a display opens. 1.4 uses port 3922, so both can run at once. */
export default defineConfig({
  root: "web",
  plugins: [react()],
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    rolldownOptions: { input: { studio: "web/studio/index.html", screen: "web/screen/index.html" } },
  },
  server: { host: "127.0.0.1", port: 3932, strictPort: true },
  preview: { host: "127.0.0.1", port: 3932, strictPort: true },
});
