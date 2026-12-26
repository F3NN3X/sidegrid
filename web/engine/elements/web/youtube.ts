// A link to a video on YouTube, as somebody copies it, and the page YouTube has for showing that video alone.

/** Names of YouTube's that a link is copied from. */
const NAMES = ["youtube.com", "www.youtube.com", "m.youtube.com", "www.youtube-nocookie.com"];
/** What stands in front of the video's id in a path. */
const PLACES = ["shorts", "live", "embed"];
const ID = /^[A-Za-z0-9_-]{11}$/;
/** They look like one, and are pages for a channel and for a list. */
const NO_ID = ["live_stream", "videoseries"];

/** The id of the video a link leads to. Undefined for every other address. */
function idIn(address: string): string | undefined {
  if (!URL.canParse(address)) return undefined;
  const { protocol, host, username, password, pathname, searchParams } = new URL(address);
  if (protocol !== "https:" || username || password) return undefined;
  const [, first, second] = pathname.split("/");
  if (host === "youtu.be") return first;
  if (!NAMES.includes(host)) return undefined;
  if (first === "watch") return searchParams.get("v") ?? undefined;
  return PLACES.includes(first) ? second : undefined;
}

/**
 * The address of the video by itself. Nothing of the link is in it but an id that can be nothing else, so what is loaded is always a page of
 * this one host.
 */
export function videoAt(address: string): string | undefined {
  const id = idIn(address);
  return id !== undefined && ID.test(id) && !NO_ID.includes(id)
    ? `https://www.youtube-nocookie.com/embed/${id}`
    : undefined;
}
