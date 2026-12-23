// Writes examples.json beside this: what Themely signs, right and wrong in each way, with the public half of the root. The tests of
// Sidegrid and of Themely read the same file, so neither can come to mean something else. The secret halves are thrown away here, so a new run
// signs everything anew: node tools/themely/examples.mjs, only when the wire changes, and then Themely gets the new file too.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { catalog, keyList, statement } from "./documents.mjs";
import { canonical, LABELS, newKey, sha256, sign } from "./sign.mjs";

const [root, otherRoot, active, retired, lost, stranger] = Array.from({ length: 6 }, newKey);
const at = new Date("2027-01-10T12:00:00Z");
const FILE = "The bytes of a file, whatever they are.";
const FOLDER = sha256("What came out of it.");
const [id, version] = ["f3nn3x.proxmox", "2.0.1"];
const may = [
  {
    id: "code",
    title: "Its own code",
    detail: "Runs its own code, shut in. It reaches nothing but what is listed here.",
  },
  { id: "server:pve#3657c4072f46", title: "Proxmox", detail: "Connects to the Proxmox you add." },
];

const list = {
  sequence: 7,
  root,
  at,
  keys: [
    { key: active, status: "active" },
    { key: retired, status: "retired" },
  ],
  revoked: [{ keyId: lost.keyId, reason: "It was lost", at: "2027-01-08T09:00:00Z" }],
};
const listed = {
  id,
  title: "Proxmox",
  author: { login: "f3nn3x", verified: true },
  kinds: ["plugin", "widgets", "screens"],
  latest: version,
  versions: [
    {
      version,
      needs: { sidegrid: "2.0.0", packages: {} },
      sha256: sha256(FILE),
      size: FILE.length,
      moves: false,
      may,
      reviewLevel: "reviewed",
      download: `/api/v1/packages/${id}/${version}.zip`,
      statement: `/api/v1/packages/${id}/${version}/themely.json`,
    },
  ],
  pulled: [{ version: "2.0.0", reason: "Lost its connection after an hour", at: "2027-01-09T09:00:00Z" }],
};
const books = { sequence: 12, key: active, packages: [listed], at };
const said = { id, version, file: sha256(FILE), folder: FOLDER, may, reviewLevel: "reviewed", key: active, at };

/** A list or a catalog that is changed and then signed all the same. */
function changed(of, key, change) {
  const doc = JSON.parse(of.body);
  change(doc);
  const body = canonical(doc);
  const label = doc.format ? LABELS.keys : LABELS.catalog;
  return { body, minisig: sign(label, body, key, "changed") };
}
/** The whole of `themely.json` as it is served. */
const served = (doc) => ({ body: JSON.stringify(doc) });
const labelled = (label, body, key) => ({ body, minisig: sign(label, body, key, "another label") });

const [keys, sold, word] = [keyList(list), catalog(books), statement(said)];
const byOldLabel = canonical(word.statement);
const cases = {
  keys: [
    ["the list", keys],
    ["of another root", keyList({ ...list, root: otherRoot }), "root"],
    ["names the root and is signed by another key", labelled(LABELS.keys, keys.body, stranger), "root"],
    [
      "with one number changed after it was signed",
      { ...keys, body: keys.body.replace('"sequence":7', '"sequence":8') },
      "signature",
    ],
    ["with a lower number than one before", keyList({ ...list, sequence: 6 }), "older"],
    [
      "with a field that isn't known",
      changed(keys, root, (doc) => Object.assign(doc, { mirror: "https://a.example" })),
      "damaged",
    ],
    ["with one in a key", changed(keys, root, (doc) => Object.assign(doc.keys[0], { trust: "all" })), "damaged"],
    [
      "with a key under the id of another",
      changed(keys, root, (doc) => Object.assign(doc.keys[0], { key: stranger.line })),
      "damaged",
    ],
    ["of a later format", changed(keys, root, (doc) => Object.assign(doc, { format: 2 })), "newer"],
  ],
  catalog: [
    ["the catalog", sold],
    ["signed with a retired key", catalog({ ...books, key: retired })],
    [
      "with a field that isn't known",
      changed(sold, active, (doc) => Object.assign(doc.packages[0], { ribbon: "new" })),
    ],
    ["with the label of Sidegrid 1.x", labelled("sidegrid catalog 1\n", sold.body, active), "signature"],
    ["with the label of a statement", labelled(LABELS.statement, sold.body, active), "signature"],
    [
      "with a byte changed after it was signed",
      { ...sold, body: sold.body.replace("Proxmox", "Proxmax") },
      "signature",
    ],
    ["signed with a key that was taken back", catalog({ ...books, key: lost }), "taken-back"],
    ["signed with a key that isn't on the list", catalog({ ...books, key: stranger }), "unknown-key"],
    ["with a lower number than one before", catalog({ ...books, sequence: 11 }), "older"],
    ["of a later schema", changed(sold, active, (doc) => Object.assign(doc, { schema: 3 })), "newer"],
    [
      "with a file that is somewhere else",
      changed(sold, active, (doc) =>
        Object.assign(doc.packages[0].versions[0], { download: "https://a.example/x.zip" }),
      ),
      "damaged",
    ],
  ],
  statement: [
    ["the statement", served(word)],
    ["signed with a retired key", served(statement({ ...said, key: retired }))],
    [
      "with the label of Sidegrid 1.x",
      served({ ...word, minisign: sign("sidegrid package review 1\n", byOldLabel, active, "1.x") }),
      "signature",
    ],
    [
      "changed after it was signed",
      served({ ...word, statement: { ...word.statement, reviewLevel: "automated" } }),
      "signature",
    ],
    ["signed with a key that was taken back", served(statement({ ...said, key: lost })), "taken-back"],
    ["signed with a key that isn't on the list", served(statement({ ...said, key: stranger })), "unknown-key"],
    ["about another package", served(statement({ ...said, id: "f3nn3x.unifi" })), "package"],
    ["about another version", served(statement({ ...said, version: "2.0.0" })), "package"],
    ["about another file", served(statement({ ...said, file: sha256("Another file.") })), "file"],
    ["with a field that isn't known", served({ ...word, statement: { ...word.statement, note: "hello" } }), "damaged"],
  ],
};

const examples = {
  about:
    "What Themely signs for Sidegrid 2, right and wrong. Made by tools/themely/examples.mjs in the repository of Sidegrid. `wrong` says why one is refused; without it, it is believed. The secret halves of the keys are gone.",
  root: root.line,
  labels: LABELS,
  seen: { keys: 7, catalog: 12 },
  package: { id, version, file: FILE, folder: FOLDER },
  // What stands behind the label when the statement is signed: whoever signs has to come to the same.
  canonical: canonical(word.statement),
  cases: Object.fromEntries(
    Object.entries(cases).map(([what, all]) => [
      what,
      all.map(([name, own, wrong]) => ({ name, wrong, body: own.body, minisig: own.minisig })),
    ]),
  ),
};
writeFileSync(join(import.meta.dirname, "examples.json"), `${JSON.stringify(examples, null, 2)}\n`);
