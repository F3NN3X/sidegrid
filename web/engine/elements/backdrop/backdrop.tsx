import { type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef } from "react";
import type { Backdrop, CardBackdrop } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Palette } from "../../theme/colors";
import { readableShare, type Tones, through, tonesOf } from "../../theme/ground";
import { overName, putOver } from "../../theme/over";
import { middleOf } from "../../theme/paint";
import { Shown, valueIn } from "../../theme/pictures";
import { readable } from "../../theme/sheet";
import type { Whole } from "../../theme/whole";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { shows } from "../image/image";
import { numberOf, switchOf } from "../sound/given";

/** So much larger one is that the card blurs: its edges, where the blur has nothing to go on, are outside. */
const LARGER = "1.1";
/** How much of it is seen, and how sharp it is, when the card says so. */
const looks = ({ dim, blur, middle }: CardBackdrop): CSSProperties => ({
  ...(middle && { objectPosition: middleOf(middle) }),
  ...(dim !== undefined && { opacity: 1 - dim / 100 }),
  ...(blur ? { filter: `blur(${blur}px)`, scale: LARGER } : undefined),
});

/** A backdrop of the widget, ready to be read. */
function reading(scope: Scope, spec: Backdrop) {
  const { drift } = spec;
  const [dim, blur, color, middle] = [
    numberOf(scope, spec.dim, 0, 100),
    numberOf(scope, spec.blur, 0, 60),
    numberOf(scope, spec.color, 0, 200),
    numberOf(scope, spec.middle, 0, 100),
  ];
  return {
    spec,
    read: scope.raw(spec.image),
    holds: spec.if === undefined ? () => true : scope.condition(spec.if),
    drifts: typeof drift === "object" ? scope.condition(drift) : switchOf(scope, drift),
    numbers: (look: Look) => ({ dim: dim(look), blur: blur(look), color: color(look), middle: middle(look) }),
  };
}

/** From so many px of blur on a picture has no small spots any more, so it is looked at in fewer parts. */
const SOFT = 16;
/** How each of the two is looked at. Of one that is sharp nearly all counts: a text can stand just there. */
const [SOFTLY, SHARPLY] = [{ side: 8 }, { ends: 0.02 }];

interface Looked {
  tones?: Tones;
  isKnown: boolean;
}
/** Looks at one picture after the other. `found` hears when it is known what the last one is made of. */
function looking(found: () => void) {
  let last: (Looked & { of: string }) | undefined;
  return (url: string, isSoft: boolean, strength: number): Looked => {
    const of = `${url} ${isSoft} ${strength}`;
    if (last?.of === of) return last;
    const mine: Looked & { of: string } = { of, isKnown: false };
    last = mine;
    void tonesOf(url, { ...(isSoft ? SOFTLY : SHARPLY), strength }).then((tones) => {
      Object.assign(mine, { tones, isKnown: true });
      if (last === mine) found();
    });
    return mine;
  };
}

/** Gives a node these properties, and takes away those it had before. */
function dressing(node: HTMLElement) {
  let had: Record<string, string> = {};
  return (rules: Record<string, string>) => {
    for (const name of Object.keys(had)) if (!Object.hasOwn(rules, name)) node.style.removeProperty(name);
    for (const [name, value] of Object.entries(rules)) if (had[name] !== value) node.style.setProperty(name, value);
    had = rules;
  };
}

/** Has the text on a card as light or as dark as it has to be on a picture that lies on it. */
function writing(node: HTMLElement, scope: Scope) {
  const body = node.parentElement?.querySelector<HTMLElement>(":scope > .body");
  if (!body) return () => {};
  const dress = dressing(body);
  return (over?: string[], palette?: Palette) => {
    const inks = over && palette ? Object.entries(readable(palette, over)) : [];
    dress(Object.fromEntries(inks.map(([name, color]) => [overName(name), color])));
    mark(body, "data-over", inks.length > 0 ? "" : undefined);
    putOver(scope, over);
  };
}

/** Titles in a colour that only this theme has: it stays as it is on any ground, and those that all themes have move. */
function ownTitles({ styles }: Whole, palette: Palette): string[] {
  const fills = ["title", "title:big"].map((key) => styles.get(key)?.text?.fill);
  return fills.flatMap((fill) => (typeof fill === "string" && fill.startsWith("my-") ? (palette[fill] ?? []) : []));
}

let last = 0;

interface Props {
  /** Of several the first that holds counts. */
  spec: Backdrop | Backdrop[];
  /** What the card says of it, which goes before what the widget says. */
  own?: CardBackdrop;
  scope: Scope;
  /** It is behind all of the card, and not behind one element. */
  isOfCard?: boolean;
}

/**
 * A picture from the data behind all of a card or of one element, faint so the text on it can be read. Where the widget says how much the
 * card covers of it, more is covered as soon as the text needs that.
 */
export function BackdropLayer({ spec, own, scope, isOfCard = false }: Props) {
  const ofCard = useRef(own);
  ofCard.current = own;
  /** What its reader asks for, to run again when something here is another. */
  const key = useMemo(() => `backdrop ${++last}`, []);
  const ref = useMemo(
    () => (node: HTMLDivElement | null) => {
      // An installed package from an earlier beta can be without a picture.
      const all = [spec].flat().filter(({ image }) => image);
      if (!node || all.length === 0) return undefined;
      const ways = all.map((one) => reading(scope, one));
      const picture = node.querySelector("img") as HTMLImageElement;
      const [dress, write] = [dressing(picture), isOfCard ? writing(node, scope) : () => {}];
      const again = () => scope.changed([key]);
      const lookAt = looking(again);
      let there: string | undefined;
      let hasMoved = false;
      const shown = new Shown(scope.source, (now) => {
        there = now?.url;
        if (now) return again();
        picture.removeAttribute("src");
        mark(node, "data-there", undefined);
        // What the text had to be on the one before isn't so any more.
        write();
      });

      /** How much of it is seen, and what the text then stands on. Undefined: nobody has looked at it yet. */
      const seen = (
        look: Look,
        url: string,
        { dim, isSoft, color }: { dim: number; isSoft: boolean; color: number },
      ) => {
        const { tones, isKnown } = lookAt(url, isSoft, color / 100);
        if (!isKnown) return undefined;
        const [under, palette, outfit] = [scope.ground(look)?.card, scope.palette(look), scope.worn(look)];
        if (!under || !palette || !outfit) return {};
        const texts = [readable(palette, under)["--text-text"], ...ownTitles(outfit.whole, palette)];
        const share = readableShare(texts, under, tones, 1 - dim / 100);
        return { share, over: through(under, tones, share) };
      };

      const stop = scope.add((look: Look) => {
        look.own(key);
        const way = ways.find(({ holds }) => holds(look));
        const { value: said, isOld: isSaidLongAgo } = way?.read(look) ?? {};
        // A picture of the user's own can follow a value.
        const inside = typeof said === "string" ? valueIn(said) : undefined;
        const value = inside ? look.live(inside) : said;
        const isOld = inside ? look.isOld(inside) : isSaidLongAgo;
        const name = typeof value === "string" && value !== "" ? value : undefined;
        mark(node, "data-wanted", name);
        shown.show(name);
        mark(node, "data-old", isOld ? "" : undefined);
        // One that moves only while something holds stays where it is meanwhile, and goes on from there.
        const isMoving = way?.drifts(look) === true;
        hasMoved = isMoving || (hasMoved && typeof way?.spec.drift === "object");
        mark(node, "data-drift", isMoving ? "" : hasMoved ? "rests" : undefined);
        if (!way || !name || !there) return write();

        const mine = ofCard.current ?? {};
        const { dim, blur = 0, color = 100, middle } = way.numbers(look);
        // A blur that the card says is as it was before a widget could say one.
        const isOwn = mine.blur !== undefined;
        const isWash = way.spec.wash === true && !isOwn;
        const by = mine.blur ?? blur;
        const isCovered = dim !== undefined && mine.dim === undefined;
        const found = isCovered ? seen(look, there, { dim, isSoft: isWash || by >= SOFT, color }) : {};
        // Until then the one before stays, as it is.
        if (!found) return;
        if (picture.getAttribute("src") !== there) picture.src = there;
        const share = mine.dim === undefined ? found.share : 1 - mine.dim / 100;
        const at = mine.middle ? middleOf(mine.middle) : middle !== undefined && `${middle}% ${middle}%`;
        const blurred = isWash ? "blur(var(--soft))" : by > 0 && `blur(${by}px)`;
        const filter = [blurred, color !== 100 && `saturate(${color}%)`].filter(Boolean).join(" ");
        dress({
          ...(share !== undefined && { opacity: String(Math.round(share * 100) / 100) }),
          ...(at && { "object-position": at }),
          ...(filter && { filter }),
          ...(by > 0 && !isWash && (isOwn ? { scale: LARGER } : { "--soft": `${by}px` })),
        });
        mark(node, "data-soft", isWash ? "wash" : by > 0 && !isOwn ? "blur" : undefined);
        write(found.over, scope.palette(look));
        mark(node, "data-there", "");
      });
      return () => {
        stop();
        shown.end();
        write();
      };
    },
    [scope, spec, key, isOfCard],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: the reader looks at what the card says, and doesn't hear of another.
  useLayoutEffect(() => scope.changed([key]), [scope, key, own]);
  return (
    <div className="backdrop" aria-hidden="true" ref={ref}>
      <div className="moves">
        <img alt="" draggable={false} />
      </div>
    </div>
  );
}

/** The picture the user put behind this card, in place of the widget's own. */
export function OwnBackdrop({ picture, scope, ...own }: CardBackdrop & { picture: string; scope: Scope }) {
  const node = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const layer = node.current as HTMLDivElement;
    const shown = shows(layer.firstElementChild as HTMLImageElement, scope.source, (isThere) =>
      mark(layer, "data-there", isThere ? "" : undefined),
    );
    const stop = shown.follow(picture, (run) => scope.add(run));
    return () => {
      stop();
      shown.end();
    };
  }, [picture, scope]);
  return (
    <div className="backdrop" aria-hidden="true" ref={node}>
      <img alt="" draggable={false} style={looks(own)} />
    </div>
  );
}
