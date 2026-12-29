// The made-up Themely without its addresses: its keys, the packages it has, one account, and what each button does.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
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

/** Which of two versions is higher, by their three numbers. */
function byNumber(one, other) {
  const [a, b] = [one, other].map((version) => version.split("-")[0].split(".").map(Number));
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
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

  /** Its author has shown it to nobody yet. */
  isDraft = false;

  /** `folder`: where it is from. One that was sent has only its `id`. */
  constructor({ folder, id }, program) {
    this.#program = program;
    this.id = id ?? basename(folder);
    if (!folder) return;
    this.#folder = resolve(folder);
    this.#add(this.#manifest().version, "The first one.", "reviewed");
  }

  /** A version that was sent, with what was found in it. */
  take(own, changes, reviewLevel) {
    this.versions.unshift({ ...own, reviewLevel, changes, at: new Date() });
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
    if (!this.#folder) return;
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
  /** The account as an author: it can be none, and can have no publisher name yet. */
  publisher = "acme";
  isAuthor = true;
  /** It is asked too often. */
  isBusy = false;
  /** What was sent, by what each is called. */
  submissions = new Map();
  #program;
  isOld = false;
  isAway = false;

  constructor(folders, program) {
    this.#program = program;
    this.packages = new Map();
    for (const folder of folders) {
      const own = new Package({ folder }, program);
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
    const packages = [...this.packages.values()].filter((own) => !own.isDraft).map((own) => own.listed());
    this.catalogs.set(sequence, catalog({ sequence, key: this.#key, packages, at }));
  }

  #rotate() {
    this.keys = [{ key: newKey(), status: "active" }, ...this.keys.map(({ key }) => ({ key, status: "retired" }))];
  }

  /** What is in the file of a package, or why it is none. */
  #look(bytes) {
    const scratch = mkdtempSync(join(tmpdir(), "sidegrid-themely-"));
    try {
      const [came, file] = [join(scratch, "came.sidegrid"), join(scratch, "package.sidegrid")];
      writeFileSync(came, bytes);
      return JSON.parse(execFileSync(this.#program, [came, file], { encoding: "utf8", stdio: "pipe" }));
    } catch (error) {
      return { wrong: String(error.stderr ?? error).slice(0, 500) };
    } finally {
      rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
    }
  }

  waitingOf = (id) => [...this.submissions.values()].find((own) => own.id === id && own.status === "pending");

  /** Every number there was, the refused ones too. */
  taken = (id) => {
    const own = this.packages.get(id);
    const sent = [...this.submissions.values()].filter((one) => one.id === id);
    const all = [...(own?.versions ?? []), ...(own?.pulled ?? []), ...sent].map(({ version }) => version);
    return [...new Set(all)].sort(byNumber).reverse();
  };

  /** Which checker it has now: the one that looked at whatever is there. */
  get checksVersion() {
    const all = [...this.packages.values()].flatMap((own) => [...own.versions, ...own.pulled]);
    return [...all, ...this.submissions.values()].find((one) => one.checksVersion)?.checksVersion ?? null;
  }

  /** The highest that wasn't refused, or none. */
  highest(id) {
    const refused = [...this.submissions.values()].filter((one) => one.id === id && one.status === "rejected");
    return this.taken(id).find((version) => !refused.some((one) => one.version === version)) ?? null;
  }

  /** Takes a package in. Gives what it is called, or why it isn't taken: `{ status, code, message, issues }`. */
  submit(bytes, changes) {
    const sum = sha256(bytes);
    const again = [...this.submissions.entries()].find(([, own]) => own.sha256 === sum);
    if (again) return { name: again[0], isNew: false };
    const looked = this.#look(bytes);
    if (looked.wrong) {
      const issues = [{ severity: "error", rule: "format", message: looked.wrong }];
      return { status: 422, code: "invalid_package", message: "The package has errors.", issues };
    }
    const { id, manifest, may, kinds } = looked;
    const { version } = manifest;
    if (id.split(".")[0] !== this.publisher)
      return { status: 403, code: "namespace_denied", message: `${id} isn't by ${this.publisher}.` };
    if (kinds.every((kind) => kind === "screens")) {
      const message = "A package with nothing but screens can't be on Themely yet.";
      return {
        status: 422,
        code: "invalid_package",
        message,
        issues: [{ severity: "error", rule: "themely", message }],
      };
    }
    const waiting = this.waitingOf(id);
    if (waiting) {
      const message = `Version ${waiting.version} still waits. Withdraw it first.`;
      return { status: 409, code: "version_rejected", message };
    }
    const highest = this.highest(id);
    if (highest && byNumber(version, highest) <= 0) {
      const message = `The version has to be higher than ${highest}.`;
      return { status: 409, code: "version_rejected", message };
    }
    if (this.taken(id).includes(version)) {
      const message = `Version ${version} already exists with different files; bump the version`;
      return { status: 409, code: "version_rejected", message };
    }
    const before = this.packages.get(id)?.latest;
    const known = new Map(before?.may.map((one) => [one.id, one]));
    const isReworded = ({ id, title, detail }) => known.get(id)?.title !== title || known.get(id)?.detail !== detail;
    let because = null;
    if (!before) because = "first";
    else if (this.packages.get(id).isDraft) because = "unpublished";
    else if (may.some((one) => !known.has(one.id))) because = "more";
    else if (may.some(isReworded)) because = "reworded";
    const name = randomUUID();
    const own = { ...looked, version, bytes, sha256: sum, changes, because, status: "pending", isChecked: false };
    this.submissions.set(name, own);
    return { name, isNew: true };
  }

  /** It is among the packages from now on. One that is the first of its kind is seen by nobody until its author wants that. */
  #accept(own) {
    own.status = "live";
    if (!this.packages.has(own.id)) {
      const made = new Package({ id: own.id }, this.#program);
      [made.isDraft, made.isMine] = [true, true];
      this.packages.set(own.id, made);
    }
    const { status: _, because, isChecked: __, note: ___, ...version } = own;
    const into = this.packages.get(own.id);
    into.take(version, own.changes, because ? "reviewed" : "automated");
    into.sign(into.latest, this.#key);
    this.#signCatalog();
  }

  /** How one stands. Its checks are over when it is asked for the second time, and then it can go live by itself. */
  submission(name) {
    const own = this.submissions.get(name);
    if (own?.isChecked && own.status === "pending" && !own.because) this.#accept(own);
    if (own) own.isChecked = own.isAsked ?? false;
    if (own) own.isAsked = true;
    return own;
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
    // The person at Themely who looks at what was sent, and then its author.
    accept: () => {
      for (const own of this.submissions.values()) if (own.status === "pending") this.#accept(own);
    },
    refuse: () => {
      for (const own of this.submissions.values())
        if (own.status === "pending") [own.status, own.note] = ["rejected", "The title is somebody else's name."];
    },
    publish: (own) => {
      own.isDraft = false;
    },
    author: () => {
      this.isAuthor = !this.isAuthor;
    },
    publisher: () => {
      this.publisher = this.publisher ? null : "acme";
    },
    busy: () => {
      this.isBusy = !this.isBusy;
    },
    // As a sign-in from before there was a library.
    narrow: () => {
      for (const [token, scope] of this.tokens) if (scope !== "publish") this.tokens.set(token, "download");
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
    if (["newer", "more", "worded", "pull", "rotate", "revoke", "old", "publish"].includes(name)) this.#signCatalog();
    return true;
  }

  /** One version, whether it is there or pulled. */
  version(id, version) {
    const own = this.packages.get(id);
    const found = own && [...own.versions, ...own.pulled].find((one) => one.version === version);
    return found && { own, found };
  }
}
