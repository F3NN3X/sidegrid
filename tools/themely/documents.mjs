// The three things Themely signs, as they go over the wire. README.md beside this says what each field is.
import { canonical, LABELS, sha256, sign, time } from "./sign.mjs";

const DAY = 24 * 3600 * 1000;

/** `keys`: `{ key, status }`. `revoked`: `{ keyId, reason, at }`. */
export function keyList({ sequence, root, keys, revoked, at }) {
  const body = canonical({
    format: 1,
    sequence,
    issuedAt: time(at),
    root: root.keyId,
    keys: keys.map(({ key, status }) => ({ keyId: key.keyId, key: key.line, status })),
    revoked,
  });
  return { sequence, body, minisig: sign(LABELS.keys, body, root, `signing keys ${sequence}`) };
}

export function catalog({ sequence, key, packages, at, days = 30 }) {
  const expiresAt = time(new Date(at.getTime() + days * DAY));
  const body = canonical({ schema: 2, sequence, issuedAt: time(at), expiresAt, packages });
  return { sequence, body, minisig: sign(LABELS.catalog, body, key, `catalog ${sequence}`) };
}

/** `themely.json` of one version. `file`: the SHA-256 of its file. `folder`: the number of what came out of it. */
export function statement({ id, version, file, folder, may, reviewLevel, key, at }) {
  const own = {
    kind: "package",
    packageId: id,
    version,
    sourceHash: file,
    manifestSha256: folder,
    grantsHash: sha256(
      may
        .map((one) => one.id)
        .sort()
        .join("\n"),
    ),
    publisherKeyId: null,
    checksVersion: 1,
    reviewLevel,
    issuedAt: time(at),
  };
  const minisign = sign(LABELS.statement, canonical(own), key, `${id} ${version} ${reviewLevel}`);
  return { statement: own, publisherKey: null, minisign };
}
