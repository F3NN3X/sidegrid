// The made-up Themely without its addresses: its keys, the packages it has, one account, and what each button does.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { catalog, keyList, statement } from "./documents.mjs";
import { newKey, sha256, time } from "./sign.mjs";

const DAY = 24 * 3600 * 1000;
const PROGRAM = "target/debug/examples/looked_at";

/** Builds what looks at a package. A test that is run by cargo has it already. */
export function buildProgram() {
  const what = ["build", "--quiet", "--locked", "-p", "sidegrid-formats", "--example", "looked_at"];
  execFileSync("cargo", what, { stdio: "inherit" });
  return resolve(PROGRAM);
}

/** One package: where it is from, how it is changed, and its versions, the newest first. */
class Package {
  versions = [];
  pulled = [];
  price = 0;
  /** The account is its author's. */
  isMine = false;
  /** It was downloaded as often as one purchase allows. */
  isUsedUp = false;
  downloads = 0;
  #folder;
  #program;
  /** How many things it asks for that its folder doesn't. */
  #more = 0;
  /** How often what it may do was said in other words. */
  #worded = 0;

  constructor(folder, program) {
    this.#folder = resolve(folder);
    this.#program = program;
    this.id = basename(this.#folder);
    this.#add(this.#manifest().version, "The first one.", "reviewed");
  }

  get latest() {
    return this.versions[0];
  }

  #manifest = () => JSON.parse(readFileSync(join(this.#folder, "sidegrid.json"), "utf8"));

  /** Packs its folder as this version. The folder itself stays as it is, and nothing stays in the temp folder. */
  #add(version, changes, reviewLevel) {
    const scratch = mkdtempSync(join(tmpdir(), "sidegrid-themely-"));
    try {
      const folder = join(scratch, this.id);
      cpSync(this.#folder, folder, { recursive: true });
      writeFileSync(join(folder, "sidegrid.json"), JSON.stringify({ ...this.#manifest(), version }));
      for (let n = 1; n <= this.#more; n++) {
        const widget = join(folder, `widgets/made-up-${n}`);
        mkdirSync(widget, { recursive: true });
        const own = { format: 1, title: `Made up ${n}`, icon: "globe", view: { web: `https://more-${n}.example/` } };
        writeFileSync(join(widget, "widget.json"), JSON.stringify(own));
      }
      const file = join(scratch, "package.sidegrid");
      const looked = JSON.parse(execFileSync(this.#program, [folder, file], { encoding: "utf8" }));
      const bytes = readFileSync(file);
      const at = new Date();
      const again = this.#worded ? ` Said anew, ${this.#worded}.` : "";
      const may = looked.may.map((one) => ({ ...one, detail: one.detail + again }));
      this.versions.unshift({ ...looked, may, version, bytes, sha256: sha256(bytes), reviewLevel, changes, at });
    } finally {
      rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
    }
  }

  /** `how`: it wants "more", or the same and says it in other words ("worded"). Left out: nothing but the number is another. */
  newer(how) {
    // Higher than all there ever were, or a pulled one would come back as something else.
    const all = [...this.versions, ...this.pulled].map((own) => own.version.split("-")[0].split(".").map(Number));
    const [a, b, c] = all.sort((x, y) => y[0] - x[0] || y[1] - x[1] || y[2] - x[2])[0];
    if (how === "more") this.#more += 1;
    if (how === "worded") this.#worded += 1;
    const says = {
      more: "It wants more than the one before.",
      worded: "What it may do is said in other words.",
    };
    this.#add(`${a}.${b}.${c + 1}`, says[how] ?? "Nothing but a newer number.", how ? "reviewed" : "automated");
  }

  pull(reason) {
    const own = this.versions.shift();
    if (own) this.pulled.unshift({ ...own, reason, pulledAt: new Date() });
  }

  sign(own, key) {
    const { id, version, folder, may, reviewLevel } = { ...own, id: this.id };
    own.signed = statement({ id, version, file: own.sha256, folder, may, reviewLevel, key, at: new Date() });
  }

  listed() {
    const { manifest, kinds } = this.latest ?? this.pulled[0];
    const at = `/api/v1/packages/${this.id}`;
    return {
      id: this.id,
      title: manifest.title,
      author: { login: this.id.split(".")[0], verified: true },
      kinds,
      latest: this.latest?.version ?? "",
      versions: this.versions.map((own) => ({
        version: own.version,
        needs: { sidegrid: own.manifest.needs?.sidegrid ?? "2.0.0", packages: own.manifest.needs?.packages ?? {} },
        sha256: own.sha256,
        size: own.bytes.length,
        moves: own.moves,
        may: own.may,
        reviewLevel: own.reviewLevel,
        download: `${at}/${own.version}.zip`,
        statement: `${at}/${own.version}/themely.json`,
      })),
      pulled: this.pulled.map(({ version, reason, pulledAt }) => ({ version, reason, at: time(pulledAt) })),
    };
  }

  /** What is shown of it and never believed. `here`: where this Themely is. */
  shelf(here) {
    const { manifest, at } = this.latest;
    return {
      id: this.id,
      about: manifest.about ?? "",
      description: `${manifest.about ?? manifest.title}\n\nThis text is from the made-up Themely.`,
      tags: manifest.tags ?? [],
      url: `${here}/product/${this.id}`,
      icon: `${here}/media/${this.id}/icon.png`,
      pictures: [`${here}/media/${this.id}/1.png`, `${here}/media/${this.id}/2.png`],
      author: { name: manifest.author, url: `${here}/authors/${this.id.split(".")[0]}` },
      price: { amount: this.price, currency: "USD" },
      rating: { average: 4.5, count: 12 },
      downloads: this.downloads,
      released: time(at),
      changes: this.versions.map((own) => ({ version: own.version, text: own.changes, at: time(own.at) })),
    };
  }
}

export class MadeUp {
  root = newKey();
  /** The active one first. */
  keys = [{ key: newKey(), status: "active" }];
  revoked = [];
  /** All that were ever signed, by their number. */
  lists = new Map();
  catalogs = new Map();
  bought = new Set();
  /** Each with its scope. */
  tokens = new Map();
  /** What the account likes and what it downloaded, with when. */
  liked = new Map();
  got = new Map();
  codes = new Map();
  isOld = false;
  isAway = false;

  constructor(folders, program) {
    this.packages = new Map();
    for (const folder of folders) {
      const own = new Package(folder, program);
      own.sign(own.latest, this.#key);
      this.packages.set(own.id, own);
    }
    this.#signKeys();
    this.#signCatalog();
  }

  get #key() {
    return this.keys[0].key;
  }

  get list() {
    return this.lists.get(this.lists.size);
  }

  get catalog() {
    return this.catalogs.get(this.catalogs.size);
  }

  /** Whether the account may have it without buying it now. */
  mayGet = (own) => own.isMine || this.bought.has(own.id);

  /** What the account bought, and those of its own that cost something. */
  purchases() {
    const own = [...this.packages.values()].filter(({ isMine, price }) => isMine && price > 0).map(({ id }) => id);
    return [...new Set([...this.bought, ...own])].sort();
  }

  maySeeLibrary = (token) => this.tokens.get(token) === "download library";

  /** The newest first, of what can be got now. */
  library() {
    const all = (own) =>
      [...own]
        .filter(([id]) => this.packages.get(id)?.latest)
        .sort(([, a], [, b]) => b - a)
        .map(([id, at]) => ({ id, at: time(at) }));
    return { favorites: all(this.liked), downloads: all(this.got) };
  }

  #signKeys() {
    const { root, keys, revoked } = this;
    const sequence = this.lists.size + 1;
    this.lists.set(sequence, keyList({ sequence, root, keys, revoked, at: new Date() }));
  }

  #signCatalog() {
    const sequence = this.catalogs.size + 1;
    // An old one is of forty days ago, and was good for thirty.
    const at = new Date(Date.now() - (this.isOld ? 40 * DAY : 0));
    const packages = [...this.packages.values()].map((own) => own.listed());
    this.catalogs.set(sequence, catalog({ sequence, key: this.#key, packages, at }));
  }

  #rotate() {
    this.keys = [{ key: newKey(), status: "active" }, ...this.keys.map(({ key }) => ({ key, status: "retired" }))];
  }

  /** What each button does. Those of a package are given it. */
  buttons = {
    newer: (own) => own.newer(),
    more: (own) => own.newer("more"),
    worded: (own) => own.newer("worded"),
    pull: (own) => own.pull("Lost its connection after an hour"),
    price: (own) => {
      own.price = own.price ? 0 : 4.5;
    },
    buy: (own) => this.bought.add(own.id),
    refund: (own) => this.bought.delete(own.id),
    like: (own) => {
      if (!this.liked.delete(own.id)) this.liked.set(own.id, new Date());
    },
    mine: (own) => {
      own.isMine = !own.isMine;
    },
    limit: (own) => {
      own.isUsedUp = !own.isUsedUp;
    },
    rotate: () => this.#rotate(),
    // The one the packages were signed with until now: what it signed doesn't hold until it is signed again.
    revoke: () => {
      if (this.keys.length === 1) this.#rotate();
      const at = time(new Date());
      const gone = this.keys.splice(1).map(({ key }) => ({ keyId: key.keyId, reason: "It was lost", at }));
      this.revoked.push(...gone);
    },
    again: () => {
      for (const own of this.packages.values()) for (const one of own.versions) own.sign(one, this.#key);
    },
    old: () => {
      this.isOld = !this.isOld;
    },
    away: () => {
      this.isAway = !this.isAway;
    },
    late: () => {
      for (const code of this.codes.values()) code.until = 0;
    },
    forget: () => this.tokens.clear(),
    // As a sign-in from before there was a library.
    narrow: () => {
      for (const token of this.tokens.keys()) this.tokens.set(token, "download");
    },
  };

  /** Presses one. False: there is no such button, or no such package. */
  press(name, id) {
    const button = Object.hasOwn(this.buttons, name) ? this.buttons[name] : undefined;
    const own = this.packages.get(id);
    if (!button || (button.length > 0 && !own)) return false;
    button(own);
    if (own?.latest && !own.latest.signed) own.sign(own.latest, this.#key);
    if (["rotate", "revoke"].includes(name)) this.#signKeys();
    if (["newer", "more", "worded", "pull", "rotate", "revoke", "old"].includes(name)) this.#signCatalog();
    return true;
  }

  /** One version, whether it is there or pulled. */
  version(id, version) {
    const own = this.packages.get(id);
    const found = own && [...own.versions, ...own.pulled].find((one) => one.version === version);
    return found && { own, found };
  }
}
