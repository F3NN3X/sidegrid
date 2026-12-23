// Whether what was built is the app as it is shipped: node tools/release/built.mjs
// A build that tries updates asks a stand-in and would take whatever that gives it. None of that may be in here, and our key has to be.
import { readFileSync } from "node:fs";
import { BUILDS, IS_REAL, LISTS, REPO, THIS } from "./names.mjs";

const { plugins } = JSON.parse(readFileSync("desktop/tauri.conf.json", "utf8"));
const app = readFileSync(`target/release/${THIS.program}.exe`);
const server = readFileSync("target/release/sidegrid-server.exe");
const command = readFileSync("target/release/sidegrid-cli.exe");
const wrong = [];
const needs = [plugins.updater.pubkey, THIS.site, `${REPO}/releases/download/`, LISTS, THIS.folder];
for (const text of needs) if (!app.includes(text)) wrong.push(`the app doesn't have ${text}`);
// The lists of the other one offer an installer that would be put beside this one.
const other = IS_REAL ? BUILDS.preview : BUILDS.real;
if (app.includes(other.lists)) wrong.push(`the app asks for the versions of ${other.name}`);
if (!server.includes(THIS.folder)) wrong.push(`the server keeps nothing in ${THIS.folder}`);
if (app.includes("SIDEGRID_TRIAL")) wrong.push("the app is one that only tries updates");
if (server.includes(BUILDS.trial.folder)) wrong.push("the server is one that only tries updates");
// The app and the command are both called sidegrid.exe where they are installed.
if (!command.includes("sidegrid check <folder")) wrong.push("the command isn't the command");
if (plugins.updater.dangerousInsecureTransportProtocol) wrong.push("the app takes updates without https");
for (const why of wrong) console.error(`::error::${why}`);
if (wrong.length > 0) process.exit(1);
console.log(`it is ${THIS.name}: it asks its own two addresses, and knows our key`);
