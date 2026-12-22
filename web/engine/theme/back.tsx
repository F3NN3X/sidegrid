// What lies behind the cards: the drawings of the theme, and over those what the screen or the page has for itself.
import { type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Page, Screen, ScreenBackground } from "../../formats/types";
import type { Source } from "../source";
import type { Readers } from "../values/readers";
import { Clip, isClip } from "./clip";
import { copyOf } from "./drawing";
import { type Tones, tonesOf } from "./ground";
import { backgroundRules, type Image, middleOf, paint, within } from "./paint";
import { asUrl, type Held, Shown } from "./pictures";
import { underOf } from "./under";
import type { Outfit } from "./wardrobe";

/** The page's own goes before that of the screen. */
export const backOf = (screen: Screen | undefined, page: Page | undefined) => page?.background ?? screen?.background;

/** The picture there is now, also on the way to another page: the one before stays until that of the next has come. */
function usePicture(name: string | undefined, source: Source, readers: Readers): Held | undefined {
  const [now, setNow] = useState<Held>();
  const shown = useMemo(() => new Shown(source, setNow), [source]);
  useEffect(() => () => shown.end(), [shown]);
  useEffect(() => shown.follow(name, (run) => readers.add(run, console.error)), [shown, name, readers]);
  return now;
}

/** Hands on what the picture is made of, each time there is another one. */
function useTones(picture: Held | undefined, told: (tones: Tones | undefined) => void) {
  useEffect(() => {
    if (!picture) return told(undefined);
    let isOver = false;
    void tonesOf(picture.url).then((tones) => !isOver && told(tones));
    return () => {
      isOver = true;
    };
  }, [picture, told]);
}

interface Rules {
  own: Record<string, string>;
  /** What covers a video. A picture has it on itself. */
  cover: string;
}

/** What the screen has for itself, as CSS. */
function rulesOf(back: ScreenBackground, picture: Held | undefined, { whole }: Outfit): Rules {
  const color = (one: string | undefined, share = 100) => {
    const found = paint(one, "own", whole.palette);
    return found && (share === 100 ? found : `color-mix(in srgb, ${found} ${share}%, transparent)`);
  };
  const flat = (found: string | undefined): Image[] => (found ? [[`linear-gradient(${found}, ${found})`, "auto"]] : []);
  const { gradient, tint } = back;
  const [from, to] = [color(gradient?.from), color(gradient?.to)];
  const over: Image[] = [
    ...flat(tint && color(tint.color, within(tint.by, 0, 100))),
    ...flat(back.dim ? color("#000000", within(back.dim, 0, 100)) : undefined),
  ];
  const isVideo = isClip(back.picture);
  const images: Image[] = [
    ...(isVideo ? [] : over),
    ...(picture
      ? [[asUrl(picture), back.fit === "contain" ? "contain" : "cover", middleOf(back.middle)] as Image]
      : []),
    ...(from && to
      ? [[`linear-gradient(${within(gradient?.angle, 0, 360) ?? 180}deg, ${from}, ${to})`, "auto"] as Image]
      : []),
  ];
  const blur = within(back.blur, 0, 60) ?? 0;
  return {
    own: {
      ...backgroundRules({ color: color(back.color) ?? "transparent", images }),
      // What is blurred is clear at its edges, so they lie outside.
      ...(blur > 0 && { filter: `blur(${blur}px)`, inset: `${-blur * 2}px` }),
    },
    cover: isVideo ? over.map(([image]) => image).join(", ") : "",
  };
}

const lies = ({ fit, middle }: ScreenBackground): CSSProperties => ({
  objectFit: fit === "contain" ? "contain" : "cover",
  objectPosition: middleOf(middle),
});

interface Given {
  source: Source;
  readers: Readers;
  outfit?: Outfit;
  back?: ScreenBackground;
  /** Nothing of it moves. */
  isStill: boolean;
  /** Hears what the picture is made of, and undefined when nobody knows. */
  told: (tones: Tones | undefined) => void;
}

export function Back({ source, readers, outfit, back, isStill, told }: Given) {
  const node = useRef<HTMLDivElement>(null);
  const own = useRef<HTMLDivElement>(null);
  const cover = useRef<HTMLDivElement>(null);
  const clip = isClip(back?.picture) ? back?.picture : undefined;
  const picture = usePicture(clip ? undefined : back?.picture, source, readers);
  useTones(picture, told);
  useLayoutEffect(() => {
    if (!node.current || !outfit) return;
    const { kit, whole } = outfit;
    const all = whole.background.drawing.flatMap((name) => {
      const drawing = kit.own(name);
      if (!drawing) return [];
      const copy = copyOf(drawing, drawing.svg.hasAttribute("preserveAspectRatio") ? undefined : "xMidYMid slice");
      copy.setAttribute("data-now", "normal");
      copy.style.setProperty("--share", "1");
      return [copy];
    });
    underOf(node.current)?.drawing.replaceChildren(...all);
  }, [outfit]);
  useLayoutEffect(() => {
    if (!own.current || !outfit || !back) return;
    const { style } = own.current;
    const { own: rules, cover: over } = rulesOf(back, picture, outfit);
    cover.current?.style.setProperty("background-image", over || "none");
    for (const [name, value] of Object.entries(rules)) style.setProperty(name, value);
    return () => {
      for (const name of Object.keys(rules)) style.removeProperty(name);
    };
  }, [outfit, back, picture]);
  return (
    <div className="back" ref={node}>
      {back && (
        <div className="own" data-motion={isStill ? undefined : back.motion} ref={own}>
          {clip && (
            <Clip key={clip} name={clip} source={source} speed={back.speed} isStill={isStill} style={lies(back)} />
          )}
          {clip && <div className="over" ref={cover} />}
        </div>
      )}
    </div>
  );
}
