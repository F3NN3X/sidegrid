// Which part of a picture stays in view where it is cut off: a share of the picture, and not of what is seen of it.

export type Middle = [number, number];
export const CENTER: Middle = [50, 50];
export const within = (at: number) => Math.round(Math.min(100, Math.max(0, at)));

interface Size {
  width: number;
  height: number;
}

/**
 * What of the picture is at this place, as a middle: that one then stays in view. `at` is a share of `room`, which the picture fills, and
 * `middle` the one it lies by now.
 */
export function pressed(at: readonly [number, number], room: Size, picture: Size, middle: Middle): Middle {
  const scale = Math.max(room.width / picture.width, room.height / picture.height);
  const along = (share: number, room: number, whole: number, now: number) =>
    within(((share * room + (now / 100) * (whole - room)) / whole) * 100);
  return [
    along(at[0], room.width, picture.width * scale, middle[0]),
    along(at[1], room.height, picture.height * scale, middle[1]),
  ];
}

/** Where a picture is on the glass, and its own size. */
export interface Seen {
  room: DOMRect;
  size: Size;
}

/** The picture or the video that is drawn in here: behind the page, or else behind the card. Undefined: there is none yet. */
export async function seenIn(box: Element): Promise<Seen | undefined> {
  const root = box.querySelector(".host")?.shadowRoot;
  const own = root?.querySelector(".back > .own");
  const video = own?.querySelector("video");
  const image = own ? undefined : root?.querySelector<HTMLImageElement>(".backdrop > img");
  const layer = video ?? own ?? image;
  if (!layer) return undefined;
  const room = layer.getBoundingClientRect();
  const of = (width: number, height: number) =>
    width > 0 && height > 0 ? { room, size: { width, height } } : undefined;
  if (video) return of(video.videoWidth, video.videoHeight);
  if (image) return of(image.naturalWidth, image.naturalHeight);
  const [, url] = /url\("(blob:[^"]+)"\)/.exec(getComputedStyle(layer).backgroundImage) ?? [];
  if (!url) return undefined;
  const picture = new Image();
  picture.src = url;
  await picture.decode().catch(() => {});
  return of(picture.naturalWidth, picture.naturalHeight);
}
