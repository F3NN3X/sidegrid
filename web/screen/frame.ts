// Which web pages a display shows in a frame. The browser holds them to the policy our page came with, which knows no more than https and the
// list; what else there is to say of an address is said here, in words.

/** Names that lead nowhere outside a home, as the checker has them. */
const HOME = /(^|\.)(localhost|local|lan|internal|home\.arpa|box)\.?$/;
/** A name without a dot, or an address of numbers. The browser writes every form of those the same way. */
const isOwn = (host: string) => HOME.test(host) || !host.includes(".") || /^[\d.]+$/.test(host) || host.startsWith("[");

/** `listed` are the origins on the user's own network that the settings have, and `here` is where this page is from. */
export function frameOf(address: string, listed: string[], here: URL | Location): { src: string } | { why: string } {
  let url: URL;
  try {
    url = new URL(address);
  } catch {
    return { why: "Enter a valid URL starting with https://." };
  }
  if (url.username || url.password) return { why: "Remove the username and password from the URL." };
  if (url.host === here.host) return { why: "Sidegrid doesn't show its own pages here." };
  // The browser shows none of those in a page that is secure, whatever the settings say.
  if (url.protocol === "http:" && here.protocol === "https:")
    return { why: "This page has no https, so a display with a secure connection can't show it." };
  if (listed.includes(url.origin)) return { src: url.href };
  if (url.protocol !== "https:" || isOwn(url.hostname))
    return { why: "Use HTTPS or allow the local address in Settings › Network." };
  return { src: url.href };
}
