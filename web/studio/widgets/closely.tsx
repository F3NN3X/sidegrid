import { type CSSProperties, useEffect, useMemo, useRef, useState } from "react";
import type { Card, Screen, Widget } from "../../formats/types.ts";
import { Segments } from "../../ui/segments.tsx";
import { oneCard } from "../draw/one.ts";
import { grown, SIZES, type SizeName, STEPS, sizesOf } from "../draw/sizes.ts";
import { Small } from "../draw/small.tsx";
import styles from "./widgets.module.css";

/** What the engine tells of each card when it has found its size: see engine/fit/card.ts. */
const FITTED = "sidegrid-fitted";

interface Props {
  widget: Widget;
  /** With the settings of the look that is chosen. */
  card: Card;
  worn: Pick<Screen, "theme" | "cards" | "font">;
  /** The name of the screen it is drawn for. */
  name: string;
}

/** One widget in the size that is chosen, with the values as they come. */
export function Closely({ widget, card, worn, name }: Props) {
  const [size, setSize] = useState<SizeName>("usual");
  const [steps, setSteps] = useState(0);
  const [isTooSmall, setTooSmall] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const sizes = useMemo(() => sizesOf(widget), [widget]);
  const isSmallest = size === "small";
  const { width, height } = isSmallest ? grown(sizes.small, sizes.usual, steps) : sizes[size];
  // Another theme or look can do with less, or need more.
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is measured again for each of these.
  useEffect(() => setSteps(0), [card, worn, widget]);
  useEffect(() => {
    const node = box.current;
    const hear = (event: Event) => {
      const isSmall = (event as CustomEvent<{ isTooSmall: boolean }>).detail.isTooSmall;
      setTooSmall(isSmall);
      if (isSmall && isSmallest) setSteps((now) => Math.min(STEPS, now + 1));
    };
    node?.addEventListener(FITTED, hear);
    return () => node?.removeEventListener(FITTED, hear);
  }, [isSmallest]);
  // A screen of less than 100 px a side there isn't, and here it is only the card.
  const screen = useMemo(
    () => ({ ...oneCard(worn, card, width, height), size: { width, height } }),
    [worn, card, width, height],
  );
  return (
    <>
      <div className={styles.stand}>
        <div ref={box} style={{ "--shape": width / height, "--own": `${width}px` } as CSSProperties}>
          <Small name={name} screen={screen} isLive />
        </div>
      </div>
      <div className={styles.sizes}>
        <Segments label="Size" options={SIZES} value={size} onValue={setSize} />
        <small>
          {`${width} × ${height} px`}
          {isTooSmall && ", too small in this theme"}
        </small>
      </div>
    </>
  );
}
