// The app is Sidegrid and its editor Sidegrid Studio; it was InfoPanel Studio until 1.4.0-beta.8. InfoPanel itself is a separate app, one of
// the data sources. These hold the three apart: what people read has the new name, what other programs and saved files depend on still
// has the old one only where it finds what an older version left (docs/desktop/README.md, "Names"), and the data source is never renamed.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { StudioLogo } from "@/components/studio/studio-logo";
import { ANY_SOURCE } from "@/lib/data-source";
import { isProfileFileType, PROFILE_FILE_TYPE } from "@/lib/import-sniff";

const read = (file: string) => readFileSync(file, "utf8");
const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);

/** Where the earlier name is still in code, how often, and why it waits. Only ever gets shorter. */
const LEFT: Record<string, [count: number, why: string]> = {
  "src-tauri/crates/sidegrid-agent/src/install.rs": [2, "tests with the hooks an InfoPanel Studio install left"],
  "src-tauri/src/lib.rs": [2, "says it couldn't move InfoPanel Studio's folders"],
  "src/help/articles/connections.md": [1, "says the Stream Deck app asks again, once, after the name"],
  "src/help/articles/welcome.md": [1, "says what the app was called"],
};

const uses = (file: string) => read(file).split("InfoPanel Studio").length - 1;

describe("the name people read", () => {
  it("is Sidegrid in the app's code, but where it says what the app was called", () => {
    const files = tracked.filter((f) => /^(src|src-tauri\/(src|pages|crates\/[^/]+\/src))\/.*\.(tsx?|rs|html|js|md|json)$/.test(f) || /^[^/]+\.html$/.test(f));
    expect(files.length).toBeGreaterThan(500);
    const found = Object.fromEntries(files.map((f) => [f, uses(f)] as const).filter(([, n]) => n > 0));
    expect(found).toEqual(Object.fromEntries(Object.entries(LEFT).map(([f, [n]]) => [f, n])));
  });

  it("is SIDEGRID_ in every environment variable, so a test never sets one the app no longer reads", () => {
    const old = new RegExp(["INFOPANEL", "STUDIO", ""].join("_"));
    const files = tracked.filter((f) => /\.(tsx?|m?js|cjs|mts|rs|md|json|ya?ml|ps1|nsh|toml)$/.test(f) && f !== "CHANGELOG.md");
    expect(files.filter((f) => old.test(read(f)))).toEqual([]);
  });

  it.each([
    ["index.html", "Sidegrid"],
    ["settings.html", "Sidegrid settings"],
    ["help.html", "Sidegrid help"],
    ["touch.html", "Sidegrid touch setup"],
    ["agent-prompt.html", "Sidegrid: an agent asks"],
    ["src-tauri/pages/start.html", "Sidegrid"],
  ])("%s is titled %s", (file, title) => {
    expect(/<title>(.*)<\/title>/.exec(read(file))?.[1]).toBe(title);
  });
});

describe("the mark", () => {
  const PATH = "M7 13V9Q7 7 9 7H14M26 7H31Q33 7 33 9V13M33 27V31Q33 33 31 33H26M14 33H9Q7 33 7 31V27";
  const TILES = ["12 13 7 14", "21 13 7 6", "21 21 7 6"];
  const tiles = (svg: string) => [...svg.matchAll(/<rect x="(\d+)" y="(\d+)" width="(\d+)" height="(\d+)"/g)].map((m) => m.slice(1).join(" "));

  it("is the same three tiles in the app, the favicon and the start page", () => {
    const logo = renderToStaticMarkup(createElement(StudioLogo, { className: "h-7" }));
    const favicon = read("public/favicon.svg");
    for (const svg of [logo, favicon]) {
      expect(svg).toContain(PATH);
      expect(tiles(svg)).toEqual(TILES);
    }
    const start = read("src-tauri/pages/common.js");
    expect(start).toContain(PATH);
    expect([...start.matchAll(/x: (\d+), y: (\d+), width: (\d+), height: (\d+), \.\.\.tile/g)].map((m) => m.slice(1).join(" "))).toEqual(TILES);
  });

  it("is decoration beside the name and takes the caller's size", () => {
    expect(renderToStaticMarkup(createElement(StudioLogo, { className: "h-7" }))).toMatch(/^<svg[^>]* class="h-7" aria-hidden="true"/);
  });

  it("has a frame for every size Windows asks for", () => {
    const ico = readFileSync("src-tauri/icons/icon.ico");
    const sizes = Array.from({ length: ico.readUInt16LE(4) }, (_, i) => ico[6 + 16 * i] || 256);
    expect(sizes).toEqual([16, 24, 32, 48, 64, 128, 256]);
  });
});

describe("the names not changed here", () => {
  it("are the data source, InfoPanel", () => {
    expect(ANY_SOURCE).toBe("InfoPanel or Rust Panel");
    expect(read("src/help/articles/import.md")).toContain("**Installed in InfoPanel**");
    expect(read("src/components/studio/first-run/steps.tsx")).toContain("InfoPanel or Rust Panel reads HWiNFO");
  });

  it("are what Sidegrid finds an InfoPanel Studio install by, to take its place", () => {
    expect(read("src-tauri/src/paths.rs")).toContain('OLD_IDENTIFIER: &str = "dev.f3nn3x.infopanel-studio"');
    expect(read("src-tauri/windows/hooks.nsh")).toContain('!define OLD_EXE "infopanel-studio.exe"');
  });
});

describe("How Windows knows it", () => {
  it("is Sidegrid, by Themely", () => {
    const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
    expect(conf).toMatchObject({ productName: "Sidegrid", identifier: "dev.themely.sidegrid", bundle: { publisher: "Themely" } });
    expect(read("src-tauri/Cargo.toml")).toMatch(/^\[package\]\r?\nname = "sidegrid"$/m);
    expect(read("src-tauri/crates/sidegrid-server/src/env.rs")).toContain('APP_ID: &str = "dev.themely.sidegrid"');
    expect(JSON.parse(read("package.json")).name).toBe("sidegrid");
  });

  it("finds its updates in Sidegrid's repository", () => {
    const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
    expect(conf.plugins.updater.endpoints).toEqual(["https://github.com/F3NN3X/sidegrid/releases/latest/download/latest.json"]);
    expect(read("src-tauri/src/updater.rs")).toContain('"https://github.com/F3NN3X/sidegrid/releases/download/updater-beta/latest.json"');
  });
});

describe("What it saves and exports", () => {
  it("carries the new name, and reads what an older version wrote", () => {
    expect(PROFILE_FILE_TYPE).toBe("sidegrid-profile");
    expect(isProfileFileType("infopanel-studio-profile")).toBe(true);
    expect(read("src/components/studio/config-file.ts")).toContain('EXPORT_NAME = "sidegrid-config.json"');
    expect(read("src-tauri/crates/sidegrid-server/src/lib.rs")).toContain('APP_ID: &str = "sidegrid"');
  });
});
