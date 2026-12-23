// The app as it is shipped, with its installer: npm run app:build
// The names come from crates/sidegrid-build/app.json, so the bundler is told the same as the programs are compiled with.
import { spawnSync } from "node:child_process";
import { THIS } from "./names.mjs";

const { name: productName, program: mainBinaryName, folder: identifier } = THIS;
const names = JSON.stringify({ productName, mainBinaryName, identifier });
const tauri = "node_modules/@tauri-apps/cli/tauri.js";
const [command = "build", ...more] = process.argv.slice(2);
const args = [tauri, command, "--config", "desktop/tauri.release.json", "--config", names, ...more];
console.log(`This is ${productName}.`);
process.exitCode = spawnSync(process.execPath, args, { stdio: "inherit" }).status ?? 1;
