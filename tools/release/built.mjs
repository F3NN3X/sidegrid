// Whether what was built is the app as it is shipped: node tools/release/built.mjs
// A build that tries updates asks a stand-in and would take whatever that gives it. None of that may be in here, and our key has to be.
import { readFileSync } from "node:fs";
import { LISTS, REPO } from "./names.mjs";

const { mainBinaryName, plugins } = JSON.parse(readFileSync("desktop/tauri.conf.json", "utf8"));
const app = readFileSync(`target/release/${mainBinaryName}.exe`);
const server = readFileSync("target/release/sidegrid-server.exe");
const wrong = [];
const needs = [
  plugins.updater.pubkey,
  "https://sidegrid.themely.dev/updates/2/",
  `${REPO}/releases/download/${LISTS}/`,
];
for (const text of needs) if (!app.includes(text)) wrong.push(`the app doesn't have ${text}`);
if (app.includes("SIDEGRID_TRIAL")) wrong.push("the app is one that only tries updates");
if (server.includes("dev.themely.sidegrid.trial")) wrong.push("the server is one that only tries updates");
if (plugins.updater.dangerousInsecureTransportProtocol) wrong.push("the app takes updates without https");
for (const why of wrong) console.error(`::error::${why}`);
if (wrong.length > 0) process.exit(1);
console.log("the app asks the two addresses of 2.0, and knows our key");
