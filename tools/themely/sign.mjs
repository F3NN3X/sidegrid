// Signing as Themely does: minisign's pre-hashed kind, Ed25519 over the BLAKE2b-512 of a label and the bytes. Every key here is made here
// and is gone when the program ends.
import { createHash, sign as ed25519, generateKeyPairSync, randomBytes } from "node:crypto";

export const LABELS = {
  keys: "themely signing keys 1\n",
  catalog: "sidegrid 2 catalog\n",
  statement: "sidegrid 2 package review\n",
};

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** A new key: `line` is the public half as minisign writes it, and `keyId` its id. */
export function newKey() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = randomBytes(8);
  const own = publicKey.export({ format: "der", type: "spki" }).subarray(-32);
  const line = Buffer.concat([Buffer.from("Ed"), id, own]).toString("base64");
  return { id, line, keyId: Buffer.from(id).reverse().toString("hex").toUpperCase(), privateKey };
}

/** The text of a `.minisig`. `comment` is for people: nobody believes it. */
export function sign(label, body, key, comment) {
  const sum = createHash("blake2b512").update(label).update(body).digest();
  const signature = ed25519(null, sum, key.privateKey);
  const whole = ed25519(null, Buffer.concat([signature, Buffer.from(comment)]), key.privateKey);
  const line = Buffer.concat([Buffer.from("ED"), key.id, signature]).toString("base64");
  return `untrusted comment: signature from the key ${key.keyId}\n${line}\ntrusted comment: ${comment}\n${whole.toString("base64")}\n`;
}

/** JSON with its keys in order and no space, so that both sides sign the same bytes. Its numbers are whole. */
export function canonical(value) {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  const keys = Object.keys(value).sort();
  return `{${keys.map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
}

/** The time as it is written everywhere. */
export const time = (at) => `${at.toISOString().slice(0, 19)}Z`;
