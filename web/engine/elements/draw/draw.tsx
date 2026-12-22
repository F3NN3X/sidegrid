import { memo, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Actions, Draw } from "../../../formats/types";
import { both, useTouched } from "../../actions/use";
import { MOST_PIXELS } from "../../effects/limits";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import type { Box, Placed } from "../../scripts/answer";
import type { Canvas } from "../../scripts/script";
import { Slots } from "../../scripts/slots";
import { readable } from "../../theme/sheet";
import { common } from "../common";

interface Places {
  all: Placed[];
  scope: Scope;
}

/** px of a place in which elements have their usual size. */
const USUAL = [150, 64];

function put(node: HTMLElement, boxes: Box[]) {
  const places = node.querySelectorAll<HTMLElement>(":scope > .place");
  for (const [i, { style }] of places.entries()) {
    const [x = 0, y = 0, w = 0, h = 0] = boxes[i] ?? [];
    [style.left, style.top, style.width, style.height] = [x, y, w, h].map((px) => `${px}px`);
    // A place has the room it has, whatever the card has: its own size says how large its elements are.
    const size = Math.max(Math.min(w / USUAL[0], h / USUAL[1]), 1);
    style.setProperty("--text", Math.min(size, 2).toFixed(2));
    style.setProperty("--number", Math.min(size, 3).toFixed(2));
  }
}

const Place = memo(function Place({ place, scope }: { place: Placed; scope: Scope }) {
  const { on, view, tap, hold } = place;
  const touched = useTouched({ tap: tap as Actions | undefined, hold: hold as Actions | undefined }, scope);
  // Text over a colour is written so that it can be read there.
  const start = useMemo(
    () =>
      scope.write((node: HTMLDivElement) => (look) => {
        const palette = scope.palette(look);
        if (!on || !palette?.[on]) return;
        for (const [name, color] of Object.entries(readable(palette, [palette[on]])))
          node.style.setProperty(name, color);
      }),
    [scope, on],
  );
  const ref = useMemo(() => both<HTMLDivElement>(start, touched?.ref), [start, touched]);
  return (
    <div className="place" ref={ref} {...touched?.props}>
      {view && <Element spec={view} scope={scope} />}
    </div>
  );
});

/** A box that the widget's script draws in, and the places it gives back for elements of ours. */
export function DrawElement({ spec, scope }: { spec: Draw; scope: Scope }) {
  const [places, setPlaces] = useState<Places>();
  const outer = useRef<HTMLDivElement>(null);
  const boxes = useRef<Box[]>([]);
  useLayoutEffect(() => {
    if (places && outer.current) put(outer.current, boxes.current);
  }, [places]);
  useLayoutEffect(() => {
    const node = outer.current;
    const script = scope.script;
    if (!node || !script) return;
    const canvas = node.firstElementChild as HTMLCanvasElement;
    const on = canvas.getContext("bitmaprenderer");
    let size: [number, number] = [0, 0];
    let palette: Record<string, string> | undefined;
    let slots: Slots | undefined;
    const drawn: Canvas = {
      name: spec.draw,
      now() {
        const [w, h] = size;
        if (!palette || w < 1 || h < 1) return undefined;
        return { w, h, scale: Math.min(devicePixelRatio || 1, Math.sqrt(MOST_PIXELS / (w * h))), palette };
      },
      take(picture, news) {
        if (picture) {
          [canvas.width, canvas.height] = [picture.width, picture.height];
          on?.transferFromImageBitmap(picture);
          node.dataset.there = "";
        }
        if (!news) return;
        boxes.current = news.boxes;
        if (news.shape !== undefined) {
          slots = new Slots(news.texts ?? []);
          return setPlaces({ all: JSON.parse(news.shape), scope: scope.place(slots) });
        }
        put(node, news.boxes);
        if (news.texts && slots) scope.changed(slots.put(news.texts));
      },
    };
    const leave = script.draws(drawn);
    const observer = new ResizeObserver(([{ contentRect }]) => {
      const [w, h] = [Math.round(contentRect.width), Math.round(contentRect.height)];
      if (w === size[0] && h === size[1]) return;
      size = [w, h];
      // What is there was made for another size.
      delete node.dataset.there;
      script.changed();
    });
    observer.observe(node);
    const stop = scope.add((look) => {
      const now = scope.palette(look);
      if (now === palette) return;
      palette = now;
      script.changed();
    });
    return () => {
      stop();
      observer.disconnect();
      leave();
    };
  }, [spec.draw, scope]);
  return (
    <div className="draw" {...common(spec)} ref={outer}>
      <canvas />
      {places?.all.map((place, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a place is told by its number, and by nothing else.
        <Place key={i} place={place} scope={places.scope} />
      ))}
    </div>
  );
}
