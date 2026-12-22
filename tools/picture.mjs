// Builds web/picture, the page that draws widgets with made-up values, into a folder. It is in no installer, so the pages' own build
// leaves it out.
import { execFileSync } from "node:child_process";
import react from "@vitejs/plugin-react";
import { build } from "vite";
import { icons } from "./icons.mjs";

const ID = "virtual:worn";
const PACKAGES = "crates/sidegrid-formats/tests/fixtures/packages";
/** The themes a picture can be drawn in: those that come with Sidegrid, and the ones the checker is tried on. */
const THEMES = {
  "sidegrid/classic": "builtin/themes/classic",
  "f3nn3x.cyberspec/cyberspec": `${PACKAGES}/f3nn3x.cyberspec/themes/cyberspec`,
  "f3nn3x.anime/anime": `${PACKAGES}/f3nn3x.anime/themes/anime`,
  "f3nn3x.everything/all": `${PACKAGES}/f3nn3x.everything/themes/all`,
};

/** `import worn from "virtual:worn"` gives each theme by its name and its palettes, as the server would: checked, and its drawings clean. */
function worn() {
  return {
    name: "sidegrid-worn",
    resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
    load(id) {
      if (id !== `\0${ID}`) return undefined;
      const asked = ["run", "--quiet", "--locked", "-p", "sidegrid-formats", "--example", "worn", "--"];
      const said = execFileSync("cargo", [...asked, ...Object.values(THEMES)], { maxBuffer: 64 * 1024 * 1024 });
      const all = JSON.parse(said);
      const named = Object.entries(THEMES).map(([name, folder]) => [name, all[folder]]);
      return `export default ${JSON.stringify(Object.fromEntries(named))}`;
    },
  };
}

export const buildPicture = (outDir) =>
  build({
    configFile: false,
    root: "web",
    logLevel: "warn",
    plugins: [react(), icons(), worn()],
    build: { outDir, emptyOutDir: true, rolldownOptions: { input: "web/picture/index.html" } },
  });
