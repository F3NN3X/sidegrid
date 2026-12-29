// The way from http to https, at the same address: a page only goes there when its browser trusts the certificate, so nobody lands on a warning.

const PATIENCE = 10_000;
const AGAIN = 300_000;

/** The same address at https. */
export const secured = ({ host, pathname, search, hash }: Location) => `https://${host}${pathname}${search}${hash}`;

/** Whether this browser gets an answer over https here. */
export async function isTrusted(): Promise<boolean> {
  const signal = AbortSignal.timeout(PATIENCE);
  const asked = fetch(`https://${location.host}/api/secure/hello`, { cache: "no-store", credentials: "omit", signal });
  return asked.then(
    ({ ok }) => ok,
    () => false,
  );
}

let looks = 0;
/**
 * Goes on at https as soon as the browser trusts it there: somebody can be about to install the certificate. The key is behind the # and
 * comes along. On this PC itself nothing goes over a network. Nothing of it is asked while `isOffered` is false.
 */
export function goSecure(isOffered: boolean) {
  clearInterval(looks);
  if (!isOffered || isSecureContext || location.protocol !== "http:") return;
  const look = async () => {
    if (await isTrusted()) location.replace(secured(location));
  };
  void look();
  looks = window.setInterval(look, AGAIN);
}
