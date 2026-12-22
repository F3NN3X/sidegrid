import { type KeyboardEvent, type PointerEvent, useRef } from "react";
import type { Screen } from "../../../formats/types.ts";
import { Small } from "../../draw/small.tsx";
import { CENTER, type Middle, pressed, seenIn, within } from "./middle.ts";
import styles from "./picture.module.css";

/** Per cent that a key moves it. */
const STEP = 5;

/** One from the internet is only seen once it is saved, and that is the one there `was`. */
export const isSeen = (picture: string | undefined, was: string | undefined) =>
  picture !== undefined && (!picture.startsWith("http") || picture === was);

interface Props {
  /** Such as `mine/desk`. */
  name: string;
  /** What is drawn: the same object as long as nothing of it is another. */
  screen: Screen;
  page: string;
  middle?: Middle;
  /** The one that `screen` has: what is chosen is drawn a moment later. */
  seen?: Middle;
  /** Left out: nothing of the picture is cut off. */
  onMiddle?: (middle: Middle) => void;
}

/** The picture in the shape it will have, with what lies over it. A press says which part of it stays in view. */
export function Lies({ name, screen, page, middle = CENTER, seen = CENTER, onMiddle }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const { width, height } = screen.size;
  const [x, y] = middle;
  /** How the picture lay when it was pressed. It follows the finger, so what is under that then is another part of it. */
  const start = useRef<{ picture: ReturnType<typeof seenIn>; middle: Middle }>(undefined);
  const point = async ({ clientX, clientY }: PointerEvent) => {
    if (!start.current) return;
    const { middle } = start.current;
    const picture = await start.current.picture;
    if (!picture) return;
    const { room, size } = picture;
    onMiddle?.(pressed([(clientX - room.left) / room.width, (clientY - room.top) / room.height], room, size, middle));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const by = { ArrowLeft: [-STEP, 0], ArrowRight: [STEP, 0], ArrowUp: [0, -STEP], ArrowDown: [0, STEP] }[event.key];
    if (!by) return;
    event.preventDefault();
    onMiddle?.([within(x + by[0]), within(y + by[1])]);
  };
  return (
    <div className={styles.lies} style={{ maxWidth: `calc(44vh * ${width / height})` }}>
      <div ref={box}>
        <Small isLive name={name} screen={screen} page={page} />
        {onMiddle && (
          <button
            type="button"
            className={styles.middle}
            aria-label={`Its middle: ${x} % from the left, ${y} % from the top. The arrow keys move it`}
            onPointerDown={(event) => {
              event.currentTarget.setPointerCapture(event.pointerId);
              start.current = { picture: seenIn(box.current as HTMLDivElement), middle: seen };
              void point(event);
            }}
            onPointerMove={(event) => event.buttons === 1 && void point(event)}
            onKeyDown={onKeyDown}
          >
            <i style={{ left: `${x}%`, top: `${y}%` }} />
          </button>
        )}
      </div>
      {onMiddle && <small>Press on what has to stay in view.</small>}
    </div>
  );
}
