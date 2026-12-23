// Looks at a signature as the app does: node tools/release/key.mjs <file> <version>, with the signature beside it as <file>.sig
// The key is the one in the app (desktop/tauri.conf.json). So a release that was signed with another one isn't published.
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { basename } from "node:path";

/** What an Ed25519 key has in front of it, so that Node takes it. */
const HEAD = Buffer.from("302a300506032b6570032100", "hex");
const text = (base64) => Buffer.from(base64.trim(), "base64").toString("utf8").split("\n");

/** Why it isn't right. Undefined when it is. `name` is the file's: by that an app knows its own from the other one's. */
export function wrongWith(bytes, signature, key, version, name) {
  const own = Buffer.from(text(key)[1], "base64");
  const [, line, comment, last] = text(signature);
  const signed = Buffer.from(line, "base64");
  const about = comment.replace(/\r$/, "").slice("trusted comment: ".length);
  if (signed.subarray(0, 2).toString() !== "ED") return "it is no signature of the kind the app knows";
  if (!signed.subarray(2, 10).equals(own.subarray(2, 10))) return "it was signed with another key than the app's";
  const publicKey = createPublicKey({ key: Buffer.concat([HEAD, own.subarray(10)]), format: "der", type: "spki" });
  const hash = createHash("blake2b512").update(bytes).digest();
  const mark = signed.subarray(10);
  if (!verify(null, hash, publicKey, mark)) return "the signature is of another file";
  const whole = Buffer.concat([mark, Buffer.from(about)]);
  if (!verify(null, whole, publicKey, Buffer.from(last, "base64"))) return "what the signature says was changed";
  const said = about.split("\t");
  if (!said.includes(`version:${version}`)) return `it wasn't signed as version ${version}`;
  if (!said.includes(`file:${name}`)) return `it wasn't signed as ${name}`;
  return undefined;
}

if (import.meta.main) {
  const [file, version] = process.argv.slice(2);
  const key = JSON.parse(readFileSync("desktop/tauri.conf.json", "utf8")).plugins.updater.pubkey;
  const wrong = wrongWith(readFileSync(file), readFileSync(`${file}.sig`, "utf8"), key, version, basename(file));
  if (wrong) {
    console.error(`${file}: ${wrong}`);
    process.exit(1);
  }
  console.log(`${file} is signed as ${version} with the key the app knows`);
}
