# Themely and Sidegrid: what goes over the wire

This is the contract between Themely, the shop for packages, and Sidegrid. Themely keeps a copy. A change is made in both, or not at
all. Beside it lies a made-up Themely that speaks it, for tests and for trying things by hand.

- [The made-up Themely](#the-made-up-themely)
- [What is signed](#what-is-signed)
- [The list of keys](#the-list-of-keys)
- [The catalog](#the-catalog)
- [The statement](#the-statement)
- [What is shown: the shelf](#what-is-shown-the-shelf)
- [The file](#the-file)
- [The account](#the-account)
- [Sending a package](#sending-a-package)
- [Installing, in order](#installing-in-order)
- [The signed examples](#the-signed-examples)

The base is `https://themely.dev`. All answers are JSON unless it says otherwise. No redirect is ever sent, and none is followed. Where a
name says "SHA-256", it is 64 small hex digits. Times are RFC 3339 in UTC, such as `2027-01-10T12:00:00Z`.

## The made-up Themely

```text
node tools/themely/themely.mjs [--port <n>] <package folder>...
```

It listens on 127.0.0.1 only, answers `403` to another `Host` or `Origin` than its own address, and prints one line when it is ready:
`{ "port", "address", "root" }`. It makes its keys when it starts, packs the folders, keeps nothing on the disk, and is forgotten when it
ends. The folders stay as they are. A real key is never given to it.

Its page has a button for each thing that can happen. A test presses them with `POST /made-up/<button>?of=<package id>`:

| Button                   | What happens                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------------------------------- |
| `newer`, `more`          | A new version, looked at by a program. One that wants more than the one before, looked at by a person |
| `pull`                   | The newest version is pulled                                                                          |
| `worded`                 | A new version that does the same, said in other words, looked at by a person                          |
| `price`, `buy`, `refund` | It costs something, or nothing again. It is bought. It is paid back                                   |
| `like`                   | It is a favourite of the account, or isn't any more                                                   |
| `mine`                   | The account is its author's, or isn't                                                                 |
| `limit`                  | It was downloaded as often as one purchase allows, or can be again                                    |
| `rotate`                 | Another key signs from now on. The one before is retired, and what it signed holds                    |
| `revoke`                 | The keys before the present one are taken back. When there is none, the key is changed first          |
| `again`                  | All versions that aren't pulled are signed again, with the present key                                |
| `old`                    | The catalog is past its date, or good again                                                           |
| `away`                   | The app gets no answer, or gets one again. The buttons go on working                                  |
| `late`                   | The codes that nobody said yes to run out                                                             |
| `forget`                 | The sign-in is taken back                                                                             |
| `accept`, `refuse`       | A person at Themely says yes or no to everything that was sent and waits                              |
| `publish`                | A package whose first version was sent is there for everybody. Before that only its author sees it    |
| `author`, `publisher`    | The account is no author, or has no publisher name. Pressed again, it is `acme`                       |
| `busy`                   | An author's app asks too often, or may ask again                                                      |
| `narrow`                 | The sign-in may only download, as one from before there was a library                                 |

Sidegrid believes the real root key only. A build with the feature `stand-in` of `sidegrid-formats` can be given another one, by its
program and not by a setting. No build that anybody gets has that.

It knows one account, whose user types the code at `/device` and presses "Yes" there.

## What is signed

All signatures are minisign's pre-hashed kind (`ED`): Ed25519 over the BLAKE2b-512 of a label and the bytes behind it. The older kind
(`Ed`) is refused. Nobody believes the comments in a `.minisig`.

| What             | Label                         | Behind it                       | Signed with     |
| ---------------- | ----------------------------- | ------------------------------- | --------------- |
| The list of keys | `themely signing keys 1\n`    | The file, byte for byte         | The root        |
| The catalog      | `sidegrid 2 catalog\n`        | The file, byte for byte         | The signing key |
| A statement      | `sidegrid 2 package review\n` | The statement as canonical JSON | The signing key |

`\n` is one line feed. The labels of InfoPanel Studio (1.x) are `sidegrid catalog 1\n` and `sidegrid package review 1\n`. None is the beginning of
another, so a signature for one is never good for another.

**Canonical JSON**: the keys of each object in the order of their bytes, no spaces, text escaped as `JSON.stringify` does it, whole numbers
from 0 to 2^53 - 1 (9007199254740991).

No key is written twice in one object of any of the three. No number in them is higher than 2^53 - 1: more than that isn't read as the same
number everywhere, and is refused.

**A version** is three whole numbers without zeros in front, with dots between, and perhaps a dash and a word of letters, digits, `.` and
`-`: `2.0.1`, `2.1.0-beta.1`. It has 40 characters at most. The word may end in a dot: `2.0.1-a.` is a version.

## The list of keys

`GET /api/v1/keys.json` and `/api/v1/keys.json.minisig`, and by number `/api/v1/keys/{sequence}.json` and `.minisig`. Others read the same
list, so it is as it always was. Header: `X-Key-List-Sequence`.

```json
{
  "format": 1,
  "issuedAt": "2027-01-10T12:00:00Z",
  "keys": [
    {
      "key": "RWQWDMibmFS6t9WYEf4JI6Ha6N0KT/XZ+YLxsoUWTIJ1/7BSXGTolHRZ",
      "keyId": "B7BA54989BC80C16",
      "status": "active"
    },
    {
      "key": "RWQZv9a+p0FU4YsVY6U9ab3ncA6A69gKKqDZaWRA7ecY7yvw8nHNeRjU",
      "keyId": "E15441A7BED6BF19",
      "status": "retired"
    }
  ],
  "revoked": [
    {
      "at": "2027-01-08T09:00:00Z",
      "keyId": "7E842397C15E1102",
      "reason": "It was lost"
    }
  ],
  "root": "6DDCFB01997BB897",
  "sequence": 7
}
```

- A field that isn't in this example makes the whole list invalid, wherever it is. A new one needs `format: 2`.
- `root` is the id of the key that signed it. Sidegrid knows one root, `CE574864C4FFE2D0`.
- `status` is `active`, `next` or `retired`. What a retired key signed still holds.
- `revoked` wins over `keys`. What such a key signed doesn't hold. Ids are 16 hex digits in capitals.
- `sequence` only rises. A list with a lower number than one that was believed before is refused. The same number again is fine.

## The catalog

`GET /api/v2/catalog.json` and `/api/v2/catalog.json.minisig`, and by number `/api/v2/catalog/{sequence}.json` and `.minisig`. Headers:
`ETag` (with `304` for `If-None-Match`), `X-Catalog-Sequence`, and `Cache-Control: public, max-age=60, s-maxage=300,
stale-while-revalidate=60`. Those by number never change.

```json
{
  "expiresAt": "2027-02-09T12:00:00Z",
  "issuedAt": "2027-01-10T12:00:00Z",
  "packages": [
    {
      "author": {
        "login": "f3nn3x",
        "verified": true
      },
      "id": "f3nn3x.proxmox",
      "kinds": ["plugin", "widgets", "screens"],
      "latest": "2.0.1",
      "pulled": [
        {
          "at": "2027-01-09T09:00:00Z",
          "reason": "Lost its connection after an hour",
          "version": "2.0.0"
        }
      ],
      "title": "Proxmox",
      "versions": [
        {
          "download": "/api/v1/packages/f3nn3x.proxmox/2.0.1.zip",
          "may": [
            {
              "detail": "Runs its own code, shut in. It reaches nothing but what is listed here.",
              "id": "code",
              "title": "Its own code"
            },
            {
              "detail": "Connects to the Proxmox you add.",
              "id": "server:pve#3657c4072f46",
              "title": "Proxmox"
            }
          ],
          "moves": false,
          "needs": {
            "packages": {},
            "sidegrid": "2.0.0"
          },
          "reviewLevel": "reviewed",
          "sha256": "7f96360a487e4e18fc5e32dd4b5f4d91267e85350a64add52d62bba074470bab",
          "size": 39,
          "statement": "/api/v1/packages/f3nn3x.proxmox/2.0.1/themely.json",
          "version": "2.0.1"
        }
      ]
    }
  ],
  "schema": 2,
  "sequence": 12
}
```

- `kinds` is what lies in the package: `plugin`, `widgets`, `themes`, `screens`. It is one product, shown under each of them. Nothing but screens is enough, once Themely has that rule (its #208).
- `sequence` only rises, also when another key signs, and has nothing to do with the one of the catalog for InfoPanel Studio. The app keeps the highest
  one it believed for each key, and refuses a catalog with a lower number than the highest of the keys that aren't taken back. So a stolen
  key that signed a very high number does no harm once it is taken back, and Themely goes on counting from its own last one.
- `expiresAt` is 30 days on. It is signed again at least once a week.
- `versions` has the newest first, and none that was pulled. `latest` is `versions[0].version`, or `""` when there is none, as in a package
  that has only pulled ones.
- An entry of `versions` that can't be read is passed over, and nothing else: the newest is then the first that can. `pulled` is always
  there, `[]` when nothing was, and is read whole: with one entry that can't be read the catalog is refused.
- `sha256` and `size` are the file's. `moves`: a theme in it has something that moves.
- `may` is what Themely found that it may do. It is shown. The app works out its own list and asks about that, because the two can be of
  different versions of the checker.
- `reviewLevel` is `automated` (a program looked at it) or `reviewed` (a person did). The first version waits for a person, and so does each
  that may do more than the last signed one. So does one whose `title` or `detail` of a permission it had is another now: the words are the
  author's in places, and no part of the `id`.
- `download` and `statement` are paths on the same address. They begin with `/api/`, and each part between two `/` has
  only letters, digits, `.`, `-` and `_`, and isn't empty, `.` or `..`. So `/api/v1/packages/f3nn3x.proxmox/2.0.1-a..zip` is one.
- **`pulled` is how a version is taken back.** It is off in every app that has it. There is no second list for Sidegrid:
  `/api/v1/revoked.json` never names one of its packages. What a catalog pulls holds after its date too, and nothing is installed from it
  then.
- Sidegrid passes over a field it doesn't know. One that it has to act on needs `schema: 3`.

The file and its signature can come from two different moments when something between keeps them. When the signature is wrong, ask once
more for the one with the number in `X-Catalog-Sequence`.

## The statement

`GET /api/v1/packages/{id}/{version}/themely.json`, also for a pulled version.

```json
{
  "statement": {
    "kind": "package",
    "packageId": "f3nn3x.proxmox",
    "version": "2.0.1",
    "sourceHash": "7f96360a487e4e18fc5e32dd4b5f4d91267e85350a64add52d62bba074470bab",
    "manifestSha256": "3327b9dc416d20bb290044be5ecc080fcc8f956a5b3f07855c30ffeab12ba92f",
    "grantsHash": "cee5ed3d7339e78c7d2ebf423486ecff23900f46b6c0f10c81416202e2232a07",
    "publisherKeyId": null,
    "checksVersion": 1,
    "reviewLevel": "reviewed",
    "issuedAt": "2027-01-10T12:00:00Z"
  },
  "publisherKey": null,
  "minisign": "untrusted comment: signature from the key B7BA54989BC80C16\nRUQWDMibmFS6tyUnADwADrtHFc9HwUyl9Fz5LFOtrzZuvgcdQD9uldefMk0Z9Lu2NRMrTnsCq2lAEWrRpVCWOn/bzw4J6nwUbww=\ntrusted comment: f3nn3x.proxmox 2.0.1 reviewed\nhhOKYdNyI/W0/a1I4++Xoj2abrcO0ZJE5Y6OeZA/kNmFlfGk+NxM3UkMnChXC6AhKuSjLxGQYGLlXYLeH1gyBA==\n"
}
```

| Field                            | What it is                                                                                      |
| -------------------------------- | ----------------------------------------------------------------------------------------------- |
| `kind`                           | `"package"`, always                                                                             |
| `packageId`, `version`           | As in the catalog                                                                               |
| `sourceHash`                     | The SHA-256 of the file, which is the catalog's `sha256`                                        |
| `manifestSha256`                 | The number of the unpacked folder, as `sidegrid_formats::digest` gives it                       |
| `grantsHash`                     | The SHA-256 of the ids in `may`, sorted and joined with a line feed. The app doesn't compare it |
| `publisherKeyId`, `publisherKey` | `null`, always. They have to be there                                                           |
| `checksVersion`                  | A whole number                                                                                  |
| `reviewLevel`, `issuedAt`        | As in the catalog, and when it was signed                                                       |

All ten fields are there, and no other. When a key is taken back, the same version can be signed again: a new statement with another
`issuedAt`, and nothing else in it is different.

## What is shown: the shelf

`GET /api/v2/shelf.json`: for all packages at once what is shown of them. It isn't signed, and nothing is decided by it. It comes
with an `ETag` of the whole text, and with `304` for `If-None-Match`.

```json
{
  "packages": [
    {
      "id": "f3nn3x.anime",
      "about": "One or two sentences.",
      "description": "As long as it likes.",
      "tags": ["light"],
      "url": "https://themely.dev/product/anime",
      "icon": "https://…/icon.png",
      "pictures": ["https://…/1.png"],
      "author": { "name": "F3NN3X", "url": "https://themely.dev/authors/f3nn3x" },
      "price": { "amount": 4.5, "currency": "USD" },
      "rating": { "average": 4.5, "count": 12 },
      "downloads": 340,
      "released": "2027-01-10T12:00:00Z",
      "changes": [{ "version": "2.0.1", "text": "What is new.", "at": "2027-01-10T12:00:00Z" }]
    }
  ]
}
```

A price is in whole units with decimals, and `0` is free. The app shows it and never works with it. One with only pulled versions isn't
on the shelf.

## The file

`GET /api/v1/packages/{id}/{version}.zip` gives the `.sidegrid` file, byte for byte as it was sent in, with `Cache-Control: private,
no-store`. A free one needs no sign-in. Errors are `{ "error": { "code", "message" } }`:

| Status | `code`           | When                                                                            |
| ------ | ---------------- | ------------------------------------------------------------------------------- |
| 401    | `unauthorized`   | It costs something and nobody is signed in, or the token isn't good (any more)  |
| 403    | `not_purchased`  | It isn't bought, or was paid back                                               |
| 403    | `download_limit` | It is bought, and downloaded as often as Themely allows. Waiting doesn't help   |
| 404    | `not_found`      | There is no such package or version                                             |
| 410    | `pulled`         | With `reason` beside `error`                                                    |
| 429    | `rate_limited`   | Too many requests from there, with `Retry-After`. The made-up one never says it |

Themely takes files of 8 MB, with 256 files of 4 MB each in them.

## The account

Signing in is RFC 8628, as in InfoPanel Studio, with `client_id=sidegrid` and the scope `download library`. `download` is for the files and the
purchases, `library` for the favorites and downloads. It can be left out, but not asked for alone. The page where the user says yes names
each:

1. `POST /api/v1/device/code` gives `device_code`, `user_code`, `verification_uri`, `verification_uri_complete`, `expires_in` (600) and
   `interval` (5).
2. The user says yes on Themely's page.
3. `POST /api/v1/device/token` with `grant_type=urn:ietf:params:oauth:grant-type:device_code` and the `device_code`, every `interval`
   seconds, gives `{ "access_token": "thm_app_…", "token_type": "Bearer", "scope": "download library", "expires_in": 31536000 }`. Until
   then it is `400` with `error`: `authorization_pending`, `slow_down`, `access_denied`, `expired_token` or `invalid_grant`.

The token goes along as `Authorization: Bearer thm_app_…`. What it may do is settled when the user says yes: one with `download` alone
stays as good as it was, and never gets more by itself. A file that is got with a token is in the account's downloads, a free one too.

`GET /api/v2/purchases` with it gives `{ "packages": ["f3nn3x.anime"] }`: what this account bought and wasn't paid back, and what it may
download without buying: an author's own that cost something, and all of those for an admin. `401` without a good token.

`GET /api/v2/library` with a token that has `library`:

```json
{
  "format": 1,
  "favorites": [{ "id": "f3nn3x.anime", "at": "2027-01-10T12:00:00Z" }],
  "downloads": [{ "id": "f3nn3x.minimal", "at": "2027-01-09T08:30:00Z" }]
}
```

What the account marked as a favorite, and what it downloaded, with when that was last. Only packages for Sidegrid that everybody can
get now, each once, the newest first, at most 500 of each. `403` with `insufficient_scope` for a good token without that scope: the user
has to sign in again. `401` without a good token.

Buying is on Themely, at the shelf's `url`. No money and no card is ever in the app.

## Sending a package

An author's app sends a package with a token of its own, which can do nothing else. All of this is asked with it, and `401` and `403` are as
for [the account](#the-account).

1. Signing in as above, with `client_id=sidegrid` and the scope `publish`, alone. The token begins with `thm_pub_`, and is over after a day
   (`expires_in` 86400). Whoever has it can send an update that goes live by itself, and that apps then install by themselves: the app keeps
   it in memory only. It sends packages for Sidegrid and nothing else (`403 forbidden`), and only its user's own, also when that is an admin.
   Its user gets an email, and can revoke it in Author settings › Packages.
2. `GET /api/v1/author` gives `{ "author": { "id", "name", "publisherName", "verified", "verificationStatus", "isAdmin" } }`. `403` with
   `insufficient_scope`: the account is no author yet. `publisherName` is `null` until the author has chosen one, and then nothing can be sent.
   `name` is the username of an author who hides their name. A package says it is by `publisherName`.
3. `GET /api/v1/author/packages/{id}?version=1.2.0`, before it is sent. Always with the `version` that is meant: a new main version can wait
   for a person where a small one doesn't. Without it, the answer is about a small one.

   ```json
   {
     "package": {
       "id": "acme.desk",
       "exists": true,
       "productUrl": "https://themely.dev/product/desk",
       "editUrl": "https://themely.dev/author/products/6f…/edit",
       "signed": { "version": "1.1.0", "checksVersion": 2, "may": [{ "id": "code", "title": "…", "detail": "…" }] },
       "waiting": null,
       "highest": "1.1.0",
       "taken": ["1.1.0", "1.0.0"],
       "nextGoesLive": "itself",
       "checksVersion": 2
     }
   }
   ```

   | Field           | What it says                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
   | --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | `exists`        | Whether there is a product. Without one the two addresses are left out                                                                                                                                                                                                                                                                                                                                                                                                                                  |
   | `productUrl`    | `null` until its author has published the product                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
   | `signed`        | The version a new one is compared with: the last one that was signed and not pulled. `null` when there is none. `checksVersion` is that of the checker which said what it may do: another one can say it differently                                                                                                                                                                                                                                                                                    |
   | `waiting`       | `{ "id", "version" }` of a version that isn't live yet. No other one is taken in before                                                                                                                                                                                                                                                                                                                                                                                                                 |
   | `highest`       | A new version has to be higher. `null` when there is none                                                                                                                                                                                                                                                                                                                                                                                                                                               |
   | `taken`         | Every number that was used, newest first, the rejected ones too: none of them can be sent again with other files                                                                                                                                                                                                                                                                                                                                                                                        |
   | `nextGoesLive`  | `itself`, or `person` when somebody looks at it first. It is no promise: it is decided once the checks are over, and until then the last version, the product and Themely's rules can change. Where the app isn't sure, it says that the version may go live by itself. It is meant for a version that may do what `signed` may and calls it the same: an `id` in `may` that is new, or one with another `title` or `detail`, makes it `person`, unless Themely trusts its author, which it doesn't say |
   | `checksVersion` | That of the checker Themely has now, which decides on the next version. Only an app with the same one can tell what it will say. `null` when it isn't known                                                                                                                                                                                                                                                                                                                                             |

   `400` for a version that is none, `422 invalid_package` for an id that is none, `403 namespace_denied` for one that can't be this author's.
4. `POST /api/v1/submissions`, `multipart/form-data` with the file as `file` and what is new as `changelog` (at most 10,000 characters), and
   a `Content-Length`. `202` with `{ "submission", "statusUrl" }`. The same bytes again are the same submission. Else
   `{ "error": { "code", "message" } }`: `409 version_rejected` (one waits already, or the version isn't higher), `403 namespace_denied`,
   `413 too_large`, `429 rate_limited`, `503`, or `422 invalid_package` with a `report` beside it, whose `issues` say what is wrong:
   `{ "severity", "rule", "file", "field", "message" }`, `file` and `field` only when they are known.
5. `GET /api/v1/submissions/{id}`, the same `submission` as it is now. Beside what it has for every package:

   | Field                   | What it says                                                                                                                                                                                                                                                                        |
   | ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | `productUrl`, `editUrl` | As above                                                                                                                                                                                                                                                                            |
   | `goesLive`              | While its `status` is `pending`, its `check.status` is `passed` and its scan has not gone wrong: `person`, or `itself`. Else `null`: nobody can say. `itself` is no promise, as above. Once it was decided that a person looks at it, it stays `person`, for the reason it had then |
   | `waitsBecause`          | Why a person looks at it: `first`, `unpublished` (the product), `more` (it may do more), `reworded`, `approval`. `null` when none of these is the reason                                                                                                                            |

   `pending` with `goesLive: "person"`, a `check.status` of `passed` and a `scan.status` of `clean` or `skipped`: it waits for that person. `rejected` has
   the reason in `reviewNote`.

A first version makes a product that is a draft. Its author adds pictures, text and a price at `editUrl`, and publishes it.

## Installing, in order

1. The list of keys, against the root.
2. The catalog, against the keys.
3. The file: its size and its `sha256`.
4. The statement: its signature, then id and version, then `sourceHash`.
5. The file is unpacked and checked, the folder's number is `manifestSha256`, and the id and version in its `sidegrid.json` are the
   statement's.
6. The app works out what it may do, and asks.

What isn't right at one step ends it, and nothing is installed. The code is `crates/sidegrid-formats/src/signed/`.

## The signed examples

`examples.json` has each of the three once as it is right, and in each way it can be wrong, with the public half of its root. The tests here
and at Themely read the same file.

- `cases.keys`, `cases.catalog` and `cases.statement` are lists of `{ name, body, minisig, wrong }`. `body` is what is served. For a
  statement the signature is in it. Without `wrong` it is believed. `versions`, where a catalog has it, are the versions
  that can be read of its first package.
- `seen` has the highest numbers there were before, those of a catalog by the id of the key that signed it.
- `package` is what the statement has to be about, with the text its file consists of and the number of its folder.
- `stolen` has a list of keys from before one was taken back, and a catalog with the highest number that was signed with that key. Both
  were believed then. After the list in `cases.keys` the first catalog in `cases.catalog` is believed all the same.
- `canonical` is what stands behind the label when the right statement is signed. Whoever signs has to come to these bytes. The
  signatures themselves can't be made again, because the secret halves of the keys are gone: they can only be checked.

`node tools/themely/examples.mjs` makes a new file with new keys. That is only for when this contract changes, and then Themely gets the
new one too.
