import { memo, useMemo } from "react";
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
}

/**
 * A page of a screen as its display draws it, as many px large as the screen says. It can't be touched. Around it is a box with `--k`: how
 * much smaller it is shown.
 */
export const Drawing = memo(function Drawing({ name, drawn, page, source }: Props) {
  const live = useMemo(() => source ?? sourceOf(name), [source, name]);
  const { width, height } = drawn.own.screen?.size ?? { width: 0, height: 0 };
  return (
    <div inert className={styles.drawing} style={{ width, height }}>
      <Stage source={live} drawn={drawn} page={page} />
    </div>
  );
});
