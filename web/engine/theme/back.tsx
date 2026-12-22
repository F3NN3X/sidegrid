// What lies behind the cards: the drawings of the theme, and over those what the screen or the page has for itself.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Page, Screen, ScreenBackground } from "../../formats/types";
import type { Source } from "../source";
import type { Readers } from "../values/readers";
import { copyOf } from "./drawing";
import { backgroundRules, type Image, paint, within } from "./paint";
import { asUrl, type Held, Shown } from "./pictures";
import { underOf } from "./under";
import type { Outfit } from "./wardrobe";
import { behindCards, type Whole } from "./whole";

/** The page's own goes before that of the screen. */
export const backOf = (screen: Screen | undefined, page: Page | undefined) => page?.background ?? screen?.background;

/** The colours the cards stand on, where the screen says them. Of a picture nobody knows. */
export function groundOf(back: ScreenBackground | undefined, whole: Whole): string[] | undefined {
  const own = (color: string | undefined) => (color?.startsWith("#") ? color : color && whole.palette[color]);
  const all = back?.gradient ? [back.gradient.from, back.gradient.to] : [back?.color];
  const colors = all.map(own).filter((color) => color !== undefined && /^#[0-9a-f]{6}$/i.test(color));
  return colors.length > 0 && !back?.picture ? (colors as string[]) : behindCards(whole);
}

/** The picture there is now, also on the way to another page: the one before stays until that of the next has come. */
function usePicture(name: string | undefined, source: Source, readers: Readers): Held | undefined {
  const [now, setNow] = useState<Held>();
  const shown = useMemo(() => new Shown(source, setNow), [source]);
  useEffect(() => () => shown.end(), [shown]);
  useEffect(() => shown.follow(name, (run) => readers.add(run, console.error)), [shown, name, readers]);
  return now;
}

/** What the screen has for itself, as CSS. */
function rulesOf(back: ScreenBackground, picture: Held | undefined, { whole }: Outfit): Record<string, string> {
  const color = (one: string | undefined, share = 100) => {
    const found = paint(one, "own", whole.palette);
    return found && (share === 100 ? found : `color-mix(in srgb, ${found} ${share}%, transparent)`);
  };
  const flat = (found: string | undefined): Image[] => (found ? [[`linear-gradient(${found}, ${found})`, "auto"]] : []);
  const { gradient, tint } = back;
  const [from, to] = [color(gradient?.from), color(gradient?.to)];
  const images: Image[] = [
    ...flat(tint && color(tint.color, within(tint.by, 0, 100))),
    ...flat(back.dim ? color("#000000", within(back.dim, 0, 100)) : undefined),
    ...(picture ? [[asUrl(picture), back.fit === "contain" ? "contain" : "cover", "center"] as Image] : []),
    ...(from && to
      ? [[`linear-gradient(${within(gradient?.angle, 0, 360) ?? 180}deg, ${from}, ${to})`, "auto"] as Image]
      : []),
  ];
  const blur = within(back.blur, 0, 60) ?? 0;
  return {
    ...backgroundRules({ color: color(back.color) ?? "transparent", images }),
    // What is blurred is clear at its edges, so they lie outside.
    ...(blur > 0 && { filter: `blur(${blur}px)`, inset: `${-blur * 2}px` }),
  };
}

interface Given {
  source: Source;
  readers: Readers;
  outfit?: Outfit;
  back?: ScreenBackground;
}

export function Back({ source, readers, outfit, back }: Given) {
  const node = useRef<HTMLDivElement>(null);
  const own = useRef<HTMLDivElement>(null);
  const picture = usePicture(back?.picture, source, readers);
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
    const rules = rulesOf(back, picture, outfit);
    for (const [name, value] of Object.entries(rules)) style.setProperty(name, value);
    return () => {
      for (const name of Object.keys(rules)) style.removeProperty(name);
    };
  }, [outfit, back, picture]);
  return (
    <div className="back" ref={node}>
      {back && <div className="own" data-motion={back.motion} ref={own} />}
    </div>
  );
}
