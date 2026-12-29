import { type ComponentProps, memo, useMemo } from "react";
import type { Size } from "../../engine/grid/place.ts";
import type { Drawn, Source } from "../../engine/source.ts";
import { Stage } from "../../engine/stage.tsx";
import styles from "./drawing.module.css";
import { sourceOf } from "./source.ts";

interface Props {
  /** Its name, such as `mine/desk`: the files beside it are found by that. */
  name: string;
  /** From useDrawn. */
  drawn: Drawn;
  /** The id of the page. Left out: the first one. */
  page?: string;
  /** Left out: the values of now, as they come. */
  source?: Source;
  /** It is what is worked on, and no small picture: a microphone that it names is open. */
  hears?: boolean;
  /** That of a display of another shape. Left out: its own. */
  size?: Size;
  /** A finger on it does what it does on a display, and a card that waits for something is away. What comes of that is for its source. */
  isTouched?: boolean;
  /** What lies over the page, such as an alert that is made up to be looked at. Left out: nothing but what is there by itself. */
  says?: ComponentProps<typeof Stage>["says"];
}

/**
 * A page of a screen as its display draws it, as many px large as the screen says. It can't be touched unless that is asked for. Around it
 * is a box with `--k`: how much smaller it is shown.
 */
export const Drawing = memo(function Drawing({ name, drawn, page, source, hears, size, isTouched, says }: Props) {
  const live = useMemo(() => source ?? sourceOf(name, hears), [source, name, hears]);
  const { width, height } = size ?? drawn.own.screen?.size ?? { width: 0, height: 0 };
  return (
    <div inert={!isTouched} className={styles.drawing} style={{ width, height }}>
      <Stage source={live} drawn={drawn} page={page} says={says} hides={isTouched} />
    </div>
  );
});
