import { type CSSProperties, type ReactNode, useCallback, useLayoutEffect, useRef, useState } from "react";
import type { Drawn } from "../../engine/source.ts";
import type { Page } from "../../formats/types.ts";
import { Drawing } from "../draw/drawing.tsx";
import edge from "../draw/edge.module.css";
import styles from "./canvas.module.css";
import { cardOf, firstOf, PARTS, type PartName, partAt, partOf } from "./parts.ts";

interface Props {
  /** The screen's name, such as `mine/desk`. */
  name: string;
  drawn: Drawn;
  page: Page;
  /** The part that is chosen. */
  part: PartName | undefined;
  /** Undefined: nothing can be chosen now. */
  onPart?: (part: PartName | undefined) => void;
  /** What floats over it, at the bottom. */
  children?: ReactNode;
}

/** What is left free round the page: beside it, over it for its name, and under it for what floats there. */
const [ROUND, HIGH, LOW] = [24, 56, 92];

type Place = { left: number; top: number; width: number; height: number };

/** The page as its display draws it, as large as there is room for. A press chooses a part of it. */
export function Canvas({ name, drawn, page, part, onPart, children }: Props) {
  const { width, height } = drawn.own.screen?.size ?? { width: 1, height: 1 };
  const box = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState<{ width: number; height: number }>();
  useLayoutEffect(() => {
    const node = box.current as HTMLDivElement;
    const look = () => setRoom({ width: node.clientWidth, height: node.clientHeight });
    look();
    const observer = new ResizeObserver(look);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const across = room ? (room.width - ROUND * 2) / width : 0;
  const k = room ? Math.max(0.05, Math.min(1, across, (room.height - HIGH - LOW) / height)) : 0;

  const rootOf = useCallback(() => frame.current?.querySelector(".host")?.shadowRoot ?? undefined, []);
  const [over, setOver] = useState<{ part: PartName; at: Place }>();
  const [at, setAt] = useState<Place>();
  const chosen = useRef<{ node: Element; part: PartName; card?: string }>(undefined);

  const placeOf = useCallback((node: Element): Place => {
    const [own, around] = [node.getBoundingClientRect(), (frame.current as Element).getBoundingClientRect()];
    return { left: own.left - around.left, top: own.top - around.top, width: own.width, height: own.height };
  }, []);
  /** Where the chosen part is now. It can be drawn anew, and is somewhere else in another theme. */
  const look = useCallback(() => {
    const root = rootOf();
    if (!root || !part) return setAt(undefined);
    const before = chosen.current;
    const isThere = before?.part === part && before.node.isConnected;
    const node = isThere ? before.node : firstOf(root, part, before?.card);
    if (!node) return setAt(undefined);
    chosen.current = { node, part, card: cardOf(node) };
    const next = placeOf(node);
    setAt((now) => (now && Object.entries(next).every(([side, px]) => now[side as keyof Place] === px) ? now : next));
  }, [part, rootOf, placeOf]);
  useLayoutEffect(look);
  // Its sizes are found again after a change, and then everything can be somewhere else.
  useLayoutEffect(() => {
    const host = frame.current?.querySelector(".host");
    if (!host || !part) return;
    const observer = new MutationObserver(look);
    observer.observe(host, { attributeFilter: ["data-fits"] });
    return () => observer.disconnect();
  }, [look, part]);

  const found = ({ clientX, clientY }: { clientX: number; clientY: number }) => {
    const root = onPart && rootOf();
    return root && partAt(root, clientX, clientY);
  };
  const size = { width: width * k, height: height * k, "--k": k } as CSSProperties;
  const title = over && PARTS[over.part]?.title;
  return (
    <div ref={box} className={styles.canvas}>
      {k > 0 && (
        <div ref={frame} className={`${edge.edge} ${styles.frame}`} style={size}>
          <p className={edge.plate}>
            <span>{page.title}</span>
            <span>{`${width} × ${height}`}</span>
          </p>
          <Drawing name={name} drawn={drawn} page={page.id} />
          <div
            className={edge.over}
            onPointerMove={(event) => {
              const node = found(event);
              const next = node && { part: partOf(node), at: placeOf(node) };
              setOver((now) => (JSON.stringify(now) === JSON.stringify(next) ? now : next));
            }}
            onPointerLeave={() => setOver(undefined)}
            onPointerDown={(event) => {
              if (event.button !== 0) return;
              const node = found(event);
              chosen.current = node && { node, part: partOf(node), card: cardOf(node) };
              onPart?.(node && partOf(node));
            }}
          >
            {over && (
              <div className={styles.under} style={over.at}>
                <span className={styles.name}>{title}</span>
              </div>
            )}
            {at && <div className={styles.chosen} style={at} />}
          </div>
        </div>
      )}
      {children}
    </div>
  );
}
