// What the made-up Themely answers at each address, as README.md beside this has it.
import { randomBytes } from "node:crypto";
import { crc32, deflateSync } from "node:zlib";
import { sha256 } from "./sign.mjs";

const MINUTE = "public, max-age=60, s-maxage=300, stale-while-revalidate=60";
const FOREVER = "public, max-age=31536000, immutable";
const GRANT = "urn:ietf:params:oauth:grant-type:device_code";

const json = (body, status = 200, headers = {}) => ({
  status,
  headers: { "content-type": "application/json", "cache-control": "no-store", ...headers },
  body: JSON.stringify(body),
});
const no = (status, code, message, more = {}, headers = {}) =>
  json({ error: { code, message }, ...more }, status, headers);
const missing = () => no(404, "not_found", "There is no such thing here.");
const page = (body) => ({ status: 200, headers: { "content-type": "text/html; charset=utf-8" }, body });

/** One of the signed files or its signature, `wanted` is the number that was asked for, or none for the newest. */
function signed(all, wanted, isSignature, header, asked) {
  const own = all.get(wanted ? Number(wanted) : all.size);
  if (!own) return missing();
  const body = isSignature ? own.minisig : own.body;
  const etag = `"${sha256(body)}"`;
  const headers = {
    "content-type": isSignature ? "text/plain; charset=utf-8" : "application/json",
    "cache-control": wanted ? FOREVER : MINUTE,
    etag,
    [header]: String(own.sequence),
  };
  return asked === etag ? { status: 304, headers, body: "" } : { status: 200, headers, body };
}

/** A plain picture in a colour of its own. */
function picture(name, width, height) {
  const colour = Buffer.from(sha256(name).slice(0, 6), "hex");
  const row = Buffer.concat([Buffer.alloc(1), Buffer.concat(Array(width).fill(colour))]);
  const part = (kind, data) => {
    const own = Buffer.concat([Buffer.from(kind), data]);
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    size.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc32(own));
    return Buffer.concat([size, own, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2], 8);
  const rows = deflateSync(Buffer.concat(Array(height).fill(row)));
  const start = Buffer.from("89504e470d0a1a0a", "hex");
  const body = Buffer.concat([start, part("IHDR", head), part("IDAT", rows), part("IEND", Buffer.alloc(0))]);
  return { status: 200, headers: { "content-type": "image/png", "cache-control": MINUTE }, body };
}

const unauthorized = (scope = "download") => {
  const headers = { "www-authenticate": `Bearer realm="themely", scope="${scope}"` };
  return no(401, "unauthorized", "Sign in to Themely first.", {}, headers);
};

/** What the account marked as a favourite and what it downloaded, for a sign-in that may see that. */
function library(themely, headers) {
  const scope = "download library";
  if (!token(themely, headers)) return unauthorized(scope);
  if (!themely.maySeeLibrary(headers.authorization.replace(/^Bearer /, ""))) {
    const more = { "www-authenticate": `Bearer realm="themely", error="insufficient_scope", scope="${scope}"` };
    return no(403, "insufficient_scope", "Sign in again to let the app see your favorites and downloads.", {}, more);
  }
  return json({ format: 1, ...themely.library() }, 200, { "cache-control": "private, no-store" });
}

/** The token that came along: true when it is a good one, false when it isn't, undefined when there is none. */
function token(themely, { authorization }) {
  if (authorization === undefined) return undefined;
  // One for sending packages can do nothing else.
  return (themely.tokens.get(authorization.replace(/^Bearer /, "")) ?? PUBLISH) !== PUBLISH;
}

function download(themely, headers, id, version) {
  const { own, found } = themely.version(id, version) ?? {};
  if (!found) return missing();
  if (found.reason) return no(410, "pulled", "This version was pulled.", { reason: found.reason });
  const isGood = token(themely, headers);
  if (isGood === false || (own.price > 0 && !isGood)) return unauthorized();
  if (own.price > 0 && !themely.mayGet(own)) return no(403, "not_purchased", "You haven't bought this.");
  if (own.price > 0 && own.isUsedUp) return no(403, "download_limit", "You downloaded this as often as you may.");
  own.downloads += 1;
  if (isGood) themely.got.set(id, new Date());
  const more = { "x-package-sha256": found.sha256, "cache-control": "private, no-store" };
  return { status: 200, headers: { "content-type": "application/zip", ...more }, body: found.bytes };
}

const PUBLISH = "publish";

/** What an author's app asks, with a token that can do nothing else. Undefined: it is none of these. */
function author(themely, { method, path, query, headers, form, sent, here }) {
  const isOne = /^\/api\/v1\/(author|submissions)(\/|$)/.test(path);
  if (!isOne) return undefined;
  const scope = themely.tokens.get(headers.authorization?.replace(/^Bearer /, ""));
  if (scope === undefined) return unauthorized(PUBLISH);
  if (scope !== PUBLISH) return no(403, "insufficient_scope", "This token may not send packages.");
  if (!themely.isAuthor) return no(403, "insufficient_scope", "This account is no author.");
  if (themely.isBusy) return no(429, "rate_limited", "Too many requests.", {}, { "retry-after": "60" });
  const { publisher } = themely;
  if (path === "/api/v1/author") {
    const own = { id: "made-up", name: "Somebody", publisherName: publisher };
    return json({ author: { ...own, verified: true, verificationStatus: "verified", isAdmin: false } });
  }
  const links = (id) => ({
    productUrl: themely.packages.get(id)?.isDraft === false ? `${here}/product/${id}` : null,
    editUrl: `${here}/product/${id}`,
  });
  const [, id] = /^\/api\/v1\/author\/packages\/([^/]+)$/.exec(path) ?? [];
  if (id) {
    if (id.split(".")[0] !== publisher) return no(403, "namespace_denied", `${id} isn't yours.`);
    const own = themely.packages.get(id);
    const [name, waiting] = [...themely.submissions].find(([, one]) => one === themely.waitingOf(id)) ?? [];
    const highest = themely.highest(id);
    const { version, checksVersion, may } = own?.latest ?? {};
    const signed = own?.latest ? { version, checksVersion, may } : null;
    const told = {
      id,
      exists: highest !== null,
      ...(highest !== null && links(id)),
      signed,
      waiting: waiting ? { id: name, version: waiting.version } : null,
      highest,
      taken: themely.taken(id),
      nextGoesLive: signed && !own.isDraft ? "itself" : "person",
      checksVersion: themely.checksVersion,
    };
    return query.has("version") ? json({ package: told }) : no(400, "bad_request", "Which version?");
  }
  const told = (name) => {
    const own = themely.submission(name);
    if (!own) return missing();
    const isPending = own.status === "pending";
    // Before its checks are over nobody knows what comes of it.
    const isKnown = isPending && own.isChecked;
    return {
      id: name,
      packageId: own.id,
      version: own.version,
      status: own.status,
      reviewNote: own.note ?? null,
      check: { status: own.isChecked || !isPending ? "passed" : "pending", report: null },
      scan: { status: own.isChecked || !isPending ? "clean" : "pending" },
      pulled: null,
      ...links(own.id),
      goesLive: isKnown ? (own.because ? "person" : "itself") : null,
      waitsBecause: isKnown ? own.because : null,
    };
  };
  if (method === "POST" && path === "/api/v1/submissions") {
    if (!sent) return no(400, "bad_request", "Send the file as file.");
    const { name, isNew, status, code, message, issues } = themely.submit(sent, String(form.get("changelog") ?? ""));
    if (!name) return no(status, code, message, issues ? { report: { passed: false, issues } } : {});
    const submission = { ...told(name), created: isNew };
    return json({ submission, statusUrl: `${here}/api/v1/submissions/${name}` }, 202);
  }
  const [, name] = /^\/api\/v1\/submissions\/([^/]+)$/.exec(path) ?? [];
  const one = name && told(name);
  return one?.id ? json({ submission: one }) : missing();
}

function newCode(themely, form, here) {
  if (form.get("client_id") !== "sidegrid") return json({ error: "invalid_client" }, 401);
  const scope = form.get("scope") ?? "download";
  if (!["download", "download library", PUBLISH].includes(scope)) return json({ error: "invalid_scope" }, 400);
  const letters = [...randomBytes(8)].map((byte) => "BCDFGHJKLMNPQRSTVWXZ"[byte % 20]).join("");
  const [device, user] = [randomBytes(32).toString("base64url"), `${letters.slice(0, 4)}-${letters.slice(4)}`];
  themely.codes.set(device, { user, scope, said: "authorization_pending", until: Date.now() + 600_000 });
  return json({
    device_code: device,
    user_code: user,
    verification_uri: `${here}/device`,
    verification_uri_complete: `${here}/device?code=${user}`,
    expires_in: 600,
    interval: 5,
  });
}

function askToken(themely, form) {
  const refused = (error) => json({ error, error_description: `The made-up Themely says ${error}.` }, 400);
  if (form.get("client_id") !== "sidegrid") return json({ error: "invalid_client" }, 401);
  if (form.get("grant_type") !== GRANT) return refused("unsupported_grant_type");
  const device = form.get("device_code");
  const code = themely.codes.get(device);
  if (!code) return refused("invalid_grant");
  if (code.until < Date.now()) return refused("expired_token");
  const isTooSoon = Date.now() - (code.asked ?? 0) < 5000;
  code.asked = Date.now();
  if (code.said === "authorization_pending" && isTooSoon) return refused("slow_down");
  if (code.said !== "yes") return refused(code.said);
  themely.codes.delete(device);
  const isPublish = code.scope === PUBLISH;
  const own = `${isPublish ? "thm_pub_" : "thm_app_"}${randomBytes(32).toString("base64url")}`;
  themely.tokens.set(own, code.scope);
  const lasts = isPublish ? 86400 : 31536000;
  return json({ access_token: own, token_type: "Bearer", scope: code.scope, expires_in: lasts });
}

/** What the app asks. Undefined: it is none of these. `here`: where this Themely is. */
export function answer(themely, asking) {
  const { method, path, headers, form, here } = asking;
  const ofAuthor = author(themely, asking);
  if (ofAuthor) return ofAuthor;
  const packages = [...themely.packages.values()];
  const asked = headers["if-none-match"];
  if (method === "POST") {
    if (path === "/api/v1/device/code") return newCode(themely, form, here);
    if (path === "/api/v1/device/token") return askToken(themely, form);
    return undefined;
  }
  const file = /^\/api\/(v1\/keys|v2\/catalog)(?:\/(\d+))?\.json(\.minisig)?$/.exec(path);
  if (file) {
    const [, what, wanted, isSignature] = file;
    return what === "v1/keys"
      ? signed(themely.lists, wanted, isSignature, "x-key-list-sequence", asked)
      : signed(themely.catalogs, wanted, isSignature, "x-catalog-sequence", asked);
  }
  if (path === "/api/v2/shelf.json")
    return json({ packages: packages.filter((own) => own.latest && !own.isDraft).map((own) => own.shelf(here)) }, 200, {
      "cache-control": MINUTE,
    });
  if (path === "/api/v2/purchases")
    return token(themely, headers) ? json({ packages: themely.purchases() }) : unauthorized();
  if (path === "/api/v2/library") return library(themely, headers);
  const [, id, version, isStatement] =
    /^\/api\/v1\/packages\/([^/]+)\/([^/]+?)(\/themely\.json|\.zip)$/.exec(path) ?? [];
  if (id && isStatement === ".zip") return download(themely, headers, id, version);
  if (id) {
    // Also of a pulled one, so that the app knows what it switches off.
    const found = themely.version(id, version)?.found;
    return found ? json(found.signed, 200, { "cache-control": "public, max-age=300" }) : missing();
  }
  const [, of, which] = /^\/media\/([^/]+)\/(icon|1|2)\.png$/.exec(path) ?? [];
  if (themely.packages.has(of)) return which === "icon" ? picture(of, 128, 128) : picture(of + which, 640, 360);
  return path.startsWith("/api/") ? missing() : undefined;
}

export { json, missing, page };
