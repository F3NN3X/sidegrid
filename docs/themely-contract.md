<!-- Mirrored from themely.dev's repository, _docs/contracts/infopanel-package-api.md at b79439b2 (feat/sidegrid-client). Themely owns this
     document: change it there, then copy it here. The package format it refers to is this repository's docs/package-format.md. -->

# Themely ↔ Sidegrid: the package API contract

**Contract 1.** This document is the HTTP contract between themely.dev and Sidegrid for
widget and theme packages. Since 2026-12-06 it also covers Rust Panel native plugins (kind
`plugin`) and the root-signed key list; see
[Rust Panel plugins](#rust-panel-plugins) and [Keys and rotation](#keys-and-rotation). It is
mirrored to Sidegrid as `docs/themely-contract.md`, so it stands alone. The two sides own
different things:

- **Sidegrid owns the package format** (`docs/package-format.md`, implemented by the
  `sidegrid-package` crate): manifests, archive rules, grants, the signed manifest, the statement and
  the catalog schema. When this document repeats any of that, the format document wins.
- **Themely owns the HTTP API**: the endpoints, auth, JSON shapes, error codes, sequence and expiry
  rules, and keys.

Base URL: `https://themely.dev/api/v1`. Every response is JSON unless noted. Every path segment that
is a package id or a version is URL-encoded.

## Contents

- [Trust model](#trust-model)
- [Signing](#signing)
- [Keys and rotation](#keys-and-rotation)
- [Rust Panel plugins](#rust-panel-plugins)
- [The catalog](#the-catalog)
- [The revoke list](#the-revoke-list)
- [Packages](#packages)
- [Auth: tokens and the device sign-in](#auth-tokens-and-the-device-sign-in)
- [Submissions](#submissions)
- [Errors](#errors)
- [Rate limits](#rate-limits)
- [Changes needed in Sidegrid](#changes-needed-in-sidegrid)
- [Changing this contract](#changing-this-contract)

## Trust model

The app trusts only what it verifies itself:

| Data | Trusted because |
| --- | --- |
| `catalog.json` | Themely's `ED` minisign signature with a pinned key, a `sequence` at least the highest seen, an `expiresAt` in the future |
| A package ZIP | Its SHA-256 equals the catalog's `sha256` for that version, and the grants the app computes equal the listed `grants` |
| `themely.json` | Themely's signature, a `manifestSha256` that matches the files, and a `grantsHash` that matches the grants |
| `revoked.json` | Themely's signature, a `version` not lower than the last held, an `expires` in the future |
| `keys.json` | The root's signature with a pinned root key, a `sequence` at least the highest seen, `root` equal to that pinned root (only for clients that pin the root; see [Keys and rotation](#keys-and-rotation)) |
| Display data (`/packages/{id}`, `/search`) | **Never trusted.** Shown only. |

The app installs only bytes it verified itself. No endpoint redirects a download.

## Signing

Every signature is minisign's pre-hashed `ED` algorithm: Ed25519 over the BLAKE2b-512 of the
message. The global signature covers the signature and the trusted comment. The legacy `Ed`
algorithm is never used. **Canonical JSON** is `sidegrid_package::sign::canonical_json`:
- object keys sorted (ASCII only);
- no whitespace;
- strings escaped as `JSON.stringify` does;
- numbers whole and non-negative.

| What | Signed bytes | Trusted comment |
| --- | --- | --- |
| `catalog.json` | `"sidegrid catalog 1\n"` + **the file's exact bytes** | `catalog <sequence>` |
| `themely.json`'s `statement` | `"sidegrid package review 1\n"` + canonical JSON of the statement | `<packageId> <version> <reviewLevel>` |
| `revoked.json`'s `list` | `"sidegrid pack revocations 1\n"` + canonical JSON of the list | `revocations <sequence>` |
| A publisher's `package.minisig` (not Themely's) | `"sidegrid package 1\n"` + canonical signed manifest | the publisher's choice |
| `keys.json` (signed by the **root**, not a signing key) | `"themely signing keys 1\n"` + **the file's exact bytes** | `signing keys <sequence>` |
| A Rust Panel plugin's `themely.json` statement | `"rust-panel plugin review 1\n"` + canonical JSON of the statement | `<packageId> <version> <reviewLevel>` |
| A Rust Panel publisher's `package.minisig` | `"rust-panel plugin 1\n"` + canonical signed manifest | the publisher's choice |

Trusted comments are informational. Verify the bytes, never the comment.

**The statement** has exactly these fields, and a verifier refuses any other:

```json
{
  "kind": "widget",
  "packageId": "plugin.alice.gpu-temps",
  "version": "1.0.0",
  "manifestSha256": "<sha256 of the signed manifest's bytes, domain included>",
  "grantsHash": "<sha256 of the sorted grants joined with \\n>",
  "publisherKeyId": "6DA7AFC0E2929A2E",
  "checksVersion": 1,
  "reviewLevel": "reviewed",
  "sourceHash": "<sha256 of the ZIP Themely serves>",
  "issuedAt": "2026-12-01T12:00:00Z"
}
```

- `publisherKeyId` is `null`, and `themely.json`'s `publisherKey` is `null`, when the package has
  no publisher signature. The author's Themely account vouches for them instead.
- When it is set, Themely verified `package.minisig` against one of the author's registered keys
  at ingest.
- `reviewLevel` is `automated` (checks only) or `reviewed` (a person reviewed these exact files
  and grants by approving the version or marking it reviewed: anyone but its author, or a Themely
  admin vouching for their own package). Uploading never counts as reviewing: an admin's own
  upload goes live at once, signed `automated`.
- `kind` is `widget`, `theme` or `plugin`. A plugin's statement is signed over the plugin review
  domain, its `grantsHash` is the SHA-256 of empty input (plugins have no grants) and
  `checksVersion` is 1.
- `sourceHash` equals the catalog's `sha256` for the version.
- Themely countersigns only packages in the new format (`widget.json` / `theme.json`), never legacy
  `pack.json` packs.

**Test vectors.** Themely's tests reproduce and verify Sidegrid's fixtures:
- `tests/fixtures/widgets/canonical-vector.json`;
- `tests/fixtures/packages/canonical-vector.json`;
- `tests/fixtures/packages/{verified,checked}/themely.json`;
- `tests/fixtures/packages/catalog.json` with its `.minisig`.

They live in Themely's `lib/packages/signing.test.ts`. Ed25519 is deterministic: Themely's signer,
given the seed and id of InfoPanel's Rust test signer (`testing::Signer::new(n)`: 32 and 8 bytes
of `n`), writes the same `.minisig` text.

## Keys and rotation

Themely has two kinds of keys. Both are minisign Ed25519 keys.

| Key | Signs | Rotates without an app release? |
| --- | --- | --- |
| **Root** (`CE574864C4FFE2D0`) | only the key list, `keys.json` | no: a client pins it |
| **Signing key** (today `ACE656E8D1ADA8FA`) | statements, the catalog and the revoke list | yes, for a client that follows the key list |

- **Format.** A public key is the usual line `RW…` (base64 of `"Ed"`, the 8-byte id and the
  32-byte key). Its id is printed as minisign prints it: 16 hex digits, the id read little-endian.
- **The root's public line** is
  `RWTQ4v/EZEhXzvqxQJpQ3577pEygaMwe69yRvcNEwodKMd+gP9nJYfXf`. It is safe to publish.

### The key list

```
GET /keys.json
GET /keys.json.minisig
GET /keys/{sequence}.json
GET /keys/{sequence}.json.minisig
```

```json
{
  "format": 1,
  "sequence": 1,
  "issuedAt": "2026-12-06T13:37:58Z",
  "root": "CE574864C4FFE2D0",
  "keys": [{ "keyId": "ACE656E8D1ADA8FA", "key": "RWT6…", "status": "active" }],
  "revoked": [{ "keyId": "…", "reason": "…", "at": "2026-12-06T12:00:00Z" }]
}
```

- **Bytes.** `keys.json` is served byte for byte as it was signed: canonical JSON, keys first by
  key id, then the revoked ones. Verify the bytes you received; never re-serialize them.
- **Strict shape.** Rust Panel refuses a list with any field not shown here (top level or in a
  key), so format 1 never gains fields: a new field needs `format: 2`, shipped to the clients first.
- **`sequence`** only rises. A client refuses a list older than the one it already accepted.
- **`root`** names the root that signed the list. A client refuses a list whose `root` is not a
  root it pins.
- **`keys`** holds the `active` key and every `retired` one. A retired key no longer signs, but
  statements it signed still verify. `next` appears only in the env-key fallback (below).
- **`revoked`** wins over everything: a revoked key id is never trusted, even when it appears in
  `keys` or in a client's built-in pins. A package whose statement only a revoked key signed is
  invalid.
- **Headers.** `X-Key-List-Sequence` and `X-Key-List-Root`. `keys.json` and its `.minisig` carry a
  strong `ETag`, `304` on `If-None-Match`, and `Cache-Control: public, max-age=60, s-maxage=60,
  stale-while-revalidate=60`. The by-sequence files are `public, max-age=31536000, immutable`.
- **Before a root exists.** The list is served unsigned with `"root": null` and the `.minisig`
  answers `404 not_configured`. A client must refuse an unsigned list. A deployment with no
  managed keys at all serves the old env-key shape
  `{ "keys": [{ "keyId", "key", "status": "active" | "next" }] }`, also unsigned.
- **Unknown sequence:** `/keys/{n}.json` answers `404 not_found`; an unsigned snapshot's
  `.minisig` answers `404 not_configured`.

### How a client trusts a signing key

- **Following the key list (Rust Panel, since 0.5.0).** The client pins only the root's public
  line (`crates/native-plugins/src/signature.rs`, `PINNED_ROOT_KEYS`), fetches `keys.json` and its
  `.minisig` at start and every six hours, verifies them, caches them in
  `%LOCALAPPDATA%\RustPanel\keys.json` + `.minisig`, and trusts the listed keys minus `revoked`. A
  rotation then needs no release; a client picks up the new key within six hours.
- **Pinning signing keys (Sidegrid today).** The client pins signing-key lines
  (`sidegrid-server/src/marketplace.rs`, `THEMELY_KEYS`, which holds `ACE656E8D1ADA8FA`) and ignores
  `keys.json`. **Every rotation then needs an app release first**, and a managed rotation makes the
  new key active at once, so its public line cannot be pinned in advance. Sidegrid has to
  adopt the key list (pin the root) before Themely rotates. See
  [Changes needed in Sidegrid](#changes-needed-in-sidegrid).

### Rotation and revocation (Themely's side)

1. A superadmin unlocks the root and rotates: a new signing key becomes active, the old one is
   retired, a new key list is published, and the catalog and revoke list are re-signed with the
   new key at once.
2. Published versions keep their statements, signed by the retired key. Themely re-signs each one
   with the new key, at the same review level, when its identical archive is submitted again or a
   moderator marks an automated version reviewed. The re-signed `themely.json` is a new statement
   with a new `issuedAt`; every other field is unchanged.
3. Only when no published version depends on it is the retired key revoked. The key list is
   republished with the key under `revoked`, and the catalog and revoke list are re-signed.
4. **Compromise.** Rotate and revoke at once. Statements only the revoked key signed stop
   verifying until they are re-signed.

The operator's procedure is `_docs/knowledge-base/recipes/themely-signing-keys.md`.

## The catalog

```
GET /catalog.json
GET /catalog.json.minisig
GET /catalog/{sequence}.json
GET /catalog/{sequence}.json.minisig
```

The shape is Sidegrid's catalog schema 1:

```json
{
  "schema": 1,
  "sequence": 418,
  "issuedAt": "2026-12-01T12:00:00Z",
  "expiresAt": "2026-12-31T12:00:00Z",
  "packages": [{
    "id": "plugin.alice.gpu-temps",
    "kind": "widget",
    "title": "GPU temperatures",
    "author": { "login": "alice", "verified": true },
    "latest": "1.0.0",
    "versions": [{
      "version": "1.0.0", "minAppVersion": "1.5.0",
      "sha256": "<sha256 of the ZIP>", "size": 18233,
      "grants": ["permission:storage", "sensors:libre.gpu."],
      "grantsHash": "…", "reviewLevel": "reviewed",
      "download": "/api/v1/packages/plugin.alice.gpu-temps/1.0.0.zip",
      "statement": "/api/v1/packages/plugin.alice.gpu-temps/1.0.0/themely.json"
    }],
    "pulled": [{ "version": "0.9.0", "reason": "Sent sensor names to an outside host", "at": "2026-11-20T09:00:00Z" }]
  }]
}
```

- **What is listed.** Widgets and themes whose Themely product is published and not archived, plus
  any widget or theme with a pulled version, whatever happened to its product since. Rust Panel
  plugins are never listed (see Plugins below). Such an entry has
  `versions: []` and `latest: ""`, so the app keeps disabling the pulled versions. `versions`
  holds every signed, unpulled version whose file is kept, newest first. `latest` is the first of
  them, or `""` when every version is pulled. `minAppVersion` may be `null`.
- **Login.** `author.login` is the publisher name in the package ids.
- **Download paths.** `download` and `statement` are paths relative to the catalog's origin.
- **Sequence.** It is stored with each snapshot and strictly rising, allocated under a lock, so no
  two catalogs share one. Snapshots are kept unchanged forever: `/catalog/{sequence}.json` always
  returns the bytes signed for that sequence.
- **Expiry.** `expiresAt` is `issuedAt` + 30 days. Themely re-signs at least weekly (a job every 5 minutes;
  a catalog older than 7 days is re-signed even when nothing changed), so a current catalog always
  has more than 3 weeks left. An expired catalog still applies `pulled` but offers no installs or
  updates.
- **Rebuilds.** A rebuild follows each publish, approval, review upgrade and pull. A product's
  publish or unpublish is picked up within 5 minutes. Content changes give a new `sequence`;
  unchanged content doesn't.
- **Caching.** `catalog.json` and its `.minisig` are served with a strong `ETag` (the sha256 of the
  body), `304` on `If-None-Match`, `Cache-Control: public, max-age=60, s-maxage=300,
  stale-while-revalidate=60`, and `X-Catalog-Sequence`. The by-sequence files are `public,
  max-age=31536000, immutable`.
- **CDN races.** Behind a CDN, `catalog.json` and `catalog.json.minisig` can come from two
  different rebuilds. A catalog whose signature doesn't verify is then not an attack. Fetch
  `/catalog/{X-Catalog-Sequence}.json.minisig` (or keep the last good catalog) and retry.
- **Unknown fields.** Within schema 1, the app ignores fields it doesn't know, so Themely may add
  display fields. A field the app must act on needs schema 2.
- **No catalog yet.** `503 unavailable` while signing isn't set up.
- **Plugins.** The catalog is Sidegrid's and never lists a Rust Panel plugin (kind
  `plugin`), published or pulled (since 0.62.1). Sidegrid's parser
  (`sidegrid-package/src/catalog.rs`) refused the whole catalog when one listing's kind was not `widget`
  or `theme`, and installed copies keep that parser, so Themely keeps plugins out regardless of what
  newer app releases accept. A plugin is reached by version through `/packages/{id}/{version}.zip`
  and its `themely.json`; a pulled plugin version is still named in the revoke list.

## The revoke list

`GET /revoked.json` serves Sidegrid's legacy revoke-list format (`pack_revocation.rs`).
It is signed with each catalog snapshot:

```json
{
  "list": {
    "format": 1,
    "version": 418,
    "expires": "2026-12-31T12:00:00Z",
    "keys": [{ "key": "RW…", "reason": "lost laptop" }],
    "packs": [{ "id": "plugin.alice.gpu-temps", "version": "0.9.0", "manifestSha256": "…", "reason": "…" }]
  },
  "minisign": "<signature over the revocations domain + canonical list>"
}
```

- `version` is the catalog sequence, so it only rises. `expires` is the catalog's `expiresAt`.
- `packs` lists every pulled version, for good, even after its product is unpublished, archived or
  deleted.
- `keys` lists the authors' revoked publisher keys, but only keys that signed a version Themely
  countersigned. An author proves a key is theirs when adding it, by signing a challenge bound to
  their account, so nobody can get someone else's key revoked.
- Caching: `public, max-age=300, s-maxage=900`.

## Packages

**Ids and kinds.** A widget's id is `plugin.<publisher>.<name>` and a theme's is
`theme.<publisher>.<name>`. The `plugin.` prefix is historical: it means **widget**, never a Rust
Panel plugin. A Rust Panel plugin's id (`<author>.<publisher>.<name>`) never starts with `plugin.`
or `theme.`: since 0.62.2 those words are never a publisher name, and the database refuses such a
plugin id even for an admin. So the prefix alone tells a widget or theme id from a plugin id.

### `GET /packages/{id}`

Display data. It is unsigned and never trusted.

```json
{
  "id": "plugin.alice.gpu-temps", "kind": "widget", "title": "GPU temperatures",
  "description": "…", "shortDescription": "…",
  "url": "https://themely.dev/product/…",
  "icon": "https://…", "screenshots": ["https://…"],
  "author": { "login": "alice", "name": "Alice", "verified": true, "url": "https://themely.dev/authors/alice" },
  "price": 0, "isFree": true,
  "rating": { "average": 4.5, "count": 12 }, "downloads": 340,
  "latest": "1.0.0",
  "versions": [{ "version": "1.0.0", "minAppVersion": "1.5.0", "reviewLevel": "reviewed", "changelog": "…", "releasedAt": "…" }]
}
```

The author's `name` follows their privacy settings, and `url` is null for a private profile. The
response is `404 not_found` for an id that isn't a published package.

### `GET /packages/{id}/{version}.zip`

The archive, **streamed with no redirect**:
- `200` with `Content-Type: application/zip`, `Content-Length`, `X-Package-SHA256` (informational;
  check the catalog's), `Cache-Control: private, no-store`;
- `410 pulled` with `{ error, reason }` for a pulled version;
- `404 not_found` otherwise.

| Package | Request | Answer |
| --- | --- | --- |
| Free | no `Authorization` | 200 |
| Free | a `download` token | 200 (recorded as that user's) |
| Paid | no `Authorization` | `401 unauthorized`, `WWW-Authenticate: Bearer realm="themely", scope="download"` |
| Paid | a token of another scope | `403 insufficient_scope` |
| Paid | a `download` token, no unrefunded purchase | `403 not_purchased` |
| Paid | a `download` token and a purchase (or the author, or an admin) | 200 |
| Any | an unknown, revoked or expired token | `401 unauthorized` |

Every 200 is recorded in Themely's download counts. A purchase's download allowance applies, and
when it is used up the answer is `429 rate_limited`.

### `GET /packages/{id}/{version}/themely.json`

`{ "statement", "publisherKey", "minisign" }`. `publisherKey` is a minisign key line or `null`.

- Only a published version is served: one that is `live` or `superseded`. A pending or rejected
  version answers `404 not_found`, and so does its `.zip`.
- A pulled version keeps its statement, so the app can recognise what it disables.
- The document changes when the version is re-signed: after an `automated` → `reviewed` upgrade,
  and after a signing-key rotation (same level, new key). It is then a new statement with a new
  `issuedAt`; the other fields never change.
- Caching: `public, max-age=300`.

### `GET /search?q=&kind=widget|theme|plugin`

`{ "results": [{ "id", "kind", "title", "shortDescription", "author" }] }`, at most 50 results,
matched on title or id. It is display data. Without `kind` it also returns Rust Panel plugins;
Sidegrid does not call it, and a client that does should pass `kind`.

## Auth: tokens and the device sign-in

**Tokens.**
- A token is `thm_pub_<43 base64url chars>` (scope `publish`) or `thm_app_<43>` (scope
  `download`), sent as `Authorization: Bearer <token>`.
- Themely stores only its SHA-256.
- A token has exactly one scope. It can be revoked by its user at any time, and may expire
  (`download` tokens after a year).
- A `publish` token also needs its user to be a Themely author.

**The device sign-in** (RFC 8628). Each client may ask only for its own scope:

| `client_id` | Scope | Token |
| --- | --- | --- |
| `sidegrid` | `download` (the default) | `thm_app_…`, a year |
| `rust-panel` | `publish` | `thm_pub_…` |

An unknown `client_id` gets `401 invalid_client`, whatever scope it asks for (before 0.62.1 it
got `400 invalid_scope`). A known client that asks for another client's scope gets
`400 invalid_scope`. The approval page names the app and what its token can do. The example below
is Sidegrid's:

```
POST /device/code            form or JSON: client_id=sidegrid[&scope=download]
→ 200 { "device_code", "user_code": "BCDF-2345", "verification_uri": "https://themely.dev/device",
        "verification_uri_complete": "https://themely.dev/device?code=BCDF-2345",
        "expires_in": 600, "interval": 5 }

POST /device/token           grant_type=urn:ietf:params:oauth:grant-type:device_code
                             &device_code=…&client_id=sidegrid
→ 200 { "access_token": "thm_app_…", "token_type": "Bearer", "scope": "download", "expires_in": 31536000 }
→ 400 { "error": "authorization_pending" | "slow_down" | "access_denied" | "expired_token"
                 | "invalid_grant" | "unsupported_grant_type", "error_description" }
→ 401 { "error": "invalid_client" }
```

- These two endpoints use RFC 8628's `{ error, error_description }` shape, not
  [Themely's](#errors).
- The user approves or denies at `/device` while signed in to Themely.
- **Polling:** poll no faster than `interval` seconds. A poll that is too fast answers `slow_down`
  and adds 5 seconds to the interval, as RFC 8628 says.
- **One-time redemption:** the device code is redeemed once. The next poll is `invalid_grant`.
- **Expiry:** an unapproved code expires after 10 minutes.
- Users see and revoke the app's tokens in Account settings › Security › Connected apps.
- The app keeps the token server-side.

### `GET /author`

`Authorization: Bearer thm_pub_…`. Who the publish token belongs to, so a client can refuse to
offer Publish before a build:

```json
{ "author": { "id": "…", "name": "…", "publisherName": "f3nn3x", "verified": true,
              "verificationStatus": "verified", "isAdmin": false } }
```

`403 insufficient_scope` when the account has no author profile (an admin without one gets a
synthetic `{ "name": "Admin", "publisherName": null, "verified": true, "isAdmin": true }`).
`Cache-Control: no-store`.

## Submissions

```
POST /submissions            Authorization: Bearer thm_pub_…
  multipart/form-data: file=<package.zip> [changelog=<text>]
  or application/json: { "githubReleaseUrl": "https://github.com/<owner>/<repo>/releases/download/<tag>/<file>.zip", "changelog"? }
```

The pipeline:
1. **Limits.** The archive is at most 8 MiB. The request must carry a `Content-Length`, and the
   body is read under a cap whatever the header says.
2. **Checks.** Themely runs `sidegrid-package check`, the same binary and rules as the app. An archive
   that carries a `plugin.toml` is a Rust Panel plugin and is checked by Themely's own plugin
   checker instead (see [Rust Panel plugins](#rust-panel-plugins)).
3. **Refusals.** `sidegrid-package check` refuses the reserved publishers (`infopanel`,
   `sidegrid`, `themely`) itself: the app's bundled packages are never distributed
   through Themely. Themely also refuses the submission when:
   - the id's publisher isn't the author's publisher name;
   - the id belongs to another author's product;
   - the version isn't higher than every version on record;
   - the ZIP carries a `themely.json`;
   - its `package.minisig` doesn't verify with one of the author's registered publisher keys.
4. **Product.** A new id creates a draft Themely product. Otherwise the version is added to the
   id's product.
5. **Background.** A theme's content check and the virus scan run in the background.
6. **Retries.** Submitting the identical archive (the same SHA-256) for a version that exists
   returns that version with `created: false` and changes nothing, except that a published version
   (live or superseded, not pulled) signed by a retired key is re-signed with the active key at the
   same review level. A pending or rejected version is never signed by a retry. The same version
   with different bytes is `409 version_rejected`.

**Answers.**
- `202` returns:

  ```json
  { "submission": { "id", "productId", "packageId", "version", "status": "pending",
                    "reviewLevel": null, "reviewNote": null,
                    "check": { "status": "passed" | "pending", "report": { "package": <sidegrid-package report> } },
                    "scan": { "status": "pending" }, "pulled": null, "created": true, "sha256": "…" },
    "statusUrl": "https://themely.dev/api/v1/submissions/<id>" }
  ```

- A refusal answers with an error and, when the checker ran, `"report": <sidegrid-package check --json>`:

  | Status | Codes |
  | --- | --- |
  | 400 | `bad_request` |
| 411 | `bad_request` (no `Content-Length`: the body must declare its size) |
  | 401 / 403 | auth |
  | 403 | `namespace_denied`, `forbidden` |
  | 409 | `version_rejected` (not higher, already exists, or one already waiting for review) |
  | 413 | `too_large`, `quota_exceeded` |
  | 415 | `bad_request` (not multipart or JSON) |
  | 422 | `invalid_package`, `id_mismatch`, `not_a_package`, `bad_signature` |
  | 503 | `checker_unavailable`, `signing_unavailable` |

**`GET /submissions/{id}`** (the same publish token, own submissions only) returns
`{ "submission": … }` as above, with `status` one of:
- `pending`: checks running, or waiting for review;
- `live`;
- `superseded`;
- `rejected`, with `reviewNote`.

A version goes live **signed `automated`** when its product is public, an earlier version is
signed and not pulled, it adds no grant, and Themely's version rules allow it. Otherwise a
moderator reviews it and it is signed **`reviewed`**.

## Rust Panel plugins

Rust Panel native plugins are a third package kind, `plugin`, listed and signed beside widgets and
themes. The full guide is `_docs/knowledge-base/recipes/rust-panel-plugins.md`.

- **Id.** `<author>.<publisher>.<name>`, lowercase, each part 1-32 (name 1-48) of `[a-z0-9-]`. The
  first segment must be the author's publisher name; the second is where it is distributed from
  (usually `themely`) and is not ownership-checked. Only a verified author (or an admin) may publish
  one. The first segment is never `plugin` or `theme` (since 0.62.2), so a plugin id never looks
  like a widget or theme id.
- **Archive.** One `plugin.toml` (`id`, `name`, `version`, `protocol`, optional `elevated` and
  `aliases`) and one Windows `.exe` beside it, at the root or in one folder; at most 8 MiB zipped
  and unpacked and 256 files. No `themely.json` in the upload.
- **Signed manifest.** `{ format: 1, kind: "plugin", id, version, files: [{ path, size, sha256 }] }`
  over every file in the plugin's folder except `package.minisig` and `themely.json`, paths relative
  to that folder in byte order, signed over `"rust-panel plugin 1\n"`.
- **Statement.** As above with `kind: "plugin"`, `grantsHash` = SHA-256 of empty input,
  `checksVersion` 1, signed over `"rust-panel plugin review 1\n"`.
- **Publishing.** The device sign-in with `client_id=rust-panel&scope=publish`, `GET /author`, then
  `POST /submissions` with the ZIP. The version goes live under the same rules as a widget.
- **Download.** `/packages/{id}/{version}.zip` serves the original archive; the statement is
  served separately at `.../themely.json`.

## Errors

Every endpoint except the two device endpoints answers errors as
`{ "error": { "code", "message" } }`, sometimes with extra fields (`reason`, `report`), and
`Cache-Control: no-store`. The codes are:

| Code | HTTP | Meaning |
| --- | --- | --- |
| `bad_request` | 400 / 415 | The request is malformed |
| `unauthorized` | 401 | No token, or an unknown, revoked or expired one |
| `insufficient_scope` | 403 | The token's scope doesn't allow this |
| `not_purchased` | 403 | A paid package the user hasn't bought |
| `forbidden` | 403 | Not the user's product |
| `namespace_denied` | 403 | The id's publisher isn't the user's, or is reserved |
| `not_found` | 404 | No such published package, version, snapshot or submission |
| `version_rejected` | 409 | The version isn't accepted on this track |
| `pulled` | 410 | The version was pulled. `reason` says why |
| `too_large` / `quota_exceeded` | 413 | Over 8 MiB, or the author's storage is full |
| `invalid_package` / `id_mismatch` / `not_a_package` / `bad_signature` | 422 | The package was refused |
| `rate_limited` | 429 | See `Retry-After` |
| `not_configured` | 404 | No root-signed key list exists yet (`keys.json.minisig`), or that snapshot is unsigned |
| `unavailable` / `checker_unavailable` / `signing_unavailable` | 503 | No catalog signed yet, package checks are down, or signing isn't set up |

## Rate limits

Limits are counted per hashed client network unless noted. A `429` carries `Retry-After`.

| Endpoints | Limit |
| --- | --- |
| Catalog, revoke list, packages, statements, search, submission status | 120 a minute (`package_api`) |
| Anonymous ZIP downloads | Themely's anonymous download limits (default 30 an hour per network, 300 per IPv6 /48) |
| ZIP downloads with a token | 60 an hour per user and package (`package_download`) |
| `POST /device/code` | 10 an hour |
| `POST /device/token` | 30 a minute per device code |
| `POST /submissions` | 20 an hour per user |

A CDN in front absorbs most catalog traffic. The app should fetch the catalog with
`If-None-Match`.

## Changes needed in Sidegrid

Themely implements the format exactly as `docs/package-format.md` and `sidegrid-package` define it. No
format change was needed. What the app still needs to do:

1. **Follow the root-signed key list instead of pinning signing keys.** Sidegrid pins
   `ACE656E8D1ADA8FA` directly today (`sidegrid-server/src/marketplace.rs`, `THEMELY_KEYS`). Pin the root
   (`RWTQ4v/EZEhXzvqxQJpQ3577pEygaMwe69yRvcNEwodKMd+gP9nJYfXf`, id `CE574864C4FFE2D0`), verify
   `keys.json` over `"themely signing keys 1\n"` + its bytes, keep the highest `sequence` seen, and
   trust its keys minus `revoked`. Until this ships, Themely cannot rotate ACE without breaking the
   marketplace for every installed Sidegrid.
2. **Skip listings of an unknown kind in the catalog.** Themely never lists plugins (since 0.62.1),
   but `sidegrid-package`'s catalog parser still refuses the whole catalog when one listing's kind is not
   `widget` or `theme`. Skipping an unknown kind within schema 1 keeps a future kind from breaking
   the app.
3. **Turn on the revoke-list fetch.** `pack_revocation::URL` already points at
   `https://themely.dev/api/v1/revoked.json`. It stays off until the key is pinned.
4. **Device sign-in.** Use `client_id=sidegrid`, keep only the `download` token, and send it
   only to `themely.dev`.
5. **Downloads.** Treat a 3xx from `/packages/{id}/{version}.zip` as an error (Themely never sends
   one). Check the ZIP's SHA-256 against the catalog, not against `X-Package-SHA256`.
6. **CDN races.** On a catalog signature mismatch, refetch by `X-Catalog-Sequence`
   (`/catalog/{sequence}.json.minisig`), or keep the last good catalog.
7. **Phase 3.** `theme.json` support in `tools/packs/themely-check.mjs` and a self-contained
   checker build, so Themely's production server can run theme content checks without an
   InfoPanel checkout.

## Changing this contract

- **Additive changes.** New endpoints and new response fields are added without a version bump.
  Clients ignore what they don't know.
- **Breaking changes.** Anything that breaks a client gets a new path (`/api/v2`), and `/api/v1`
  stays until the app versions that use it are gone.
- **Format changes** (manifests, grants, signing bytes, catalog schema) start in Sidegrid's
  `docs/package-format.md`. They reach Themely only after the app that reads them has shipped.
