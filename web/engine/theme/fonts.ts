// The fonts of themes, loaded from their bytes and under names of our own: no theme can put another font in the place of one of these, and
// the page never asks anybody for one by an address.

export interface Face {
  /** The same for the same bytes in the same place. */
  key: string;
  /** What it is a face of: all of those have one name. */
  font: string;
  weight?: string;
  slant?: boolean;
  /** Undefined when it isn't there. It fails when it can be tried again. */
  read: () => Promise<Blob | undefined>;
}

interface Held {
  font: string;
  users: number;
  loaded: Promise<FontFace | undefined>;
}
const held = new Map<string, Held>();

/** So many fonts keep their name when nobody holds them: with the same one, the sizes that were found for a theme still count. */
const MOST = 100;
/** The one that was asked for last is the last one. */
const names = new Map<string, string>();
let last = 0;
/** The name a sheet has for a font of a theme. It is made of a number alone, and no other font ever has it. */
function familyFor(font: string): string {
  const known = names.get(font) ?? `"sidegrid-${++last}"`;
  names.delete(font);
  names.set(font, known);
  if (names.size > MOST) forget();
  return known;
}

function forget() {
  const isHeld = new Set([...held.values()].map(({ font }) => font));
  // The last one is only just asked for.
  const old = [...names.keys()].slice(0, -1).find((font) => !isHeld.has(font));
  if (old !== undefined) names.delete(old);
}

const WEIGHT = /^[1-9]\d{0,2}( [1-9]\d{0,2})?$/;

async function load({ weight, slant, read }: Face, family: string): Promise<FontFace | undefined> {
  const file = await read();
  if (!file) return undefined;
  const bytes = await file.arrayBuffer();
  const about = { weight: weight && WEIGHT.test(weight) ? weight : "normal", style: slant ? "italic" : "normal" };
  try {
    return await new FontFace(family.replaceAll('"', ""), bytes, about).load();
  } catch {
    // These bytes are no font.
    return undefined;
  }
}

/** Has the page have this font until it is left, and gives its name in a sheet. Whether it is one is said when that is known. */
export function wear(face: Face): { family: string; isThere: Promise<boolean>; leave: () => void } {
  const { key, font } = face;
  const family = familyFor(font);
  const one = held.get(key) ?? { font, users: 0, loaded: load(face, family) };
  held.set(key, one);
  one.users++;
  let isWorn = true;
  const leave = () => {
    if (!isWorn) return;
    isWorn = false;
    if (--one.users > 0) return;
    if (held.get(key) === one) held.delete(key);
    void one.loaded.then((font) => font && document.fonts.delete(font)).catch(() => {});
  };
  const isThere = one.loaded.then((font) => {
    if (font && one.users > 0) document.fonts.add(font);
    return font !== undefined;
  });
  isThere.catch(leave);
  return { family, isThere, leave };
}
