import { type CSSProperties, type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type Face, wear } from "../../../engine/theme/fonts.ts";
import { drawnWith } from "../../../screen/source.ts";
import { wait } from "../../draw/turns.ts";
import { ask } from "../../server.ts";

/** The files of a font, for whoever draws a few letters in it. Another `key` for another font. */
export interface Letters {
  key: string;
  faces: () => Promise<Face[]>;
}

const { font: filesOf } = drawnWith(ask, "");

/** Those of a font of the library. */
export const lettersOf = (id: string): Letters => ({
  key: `mine/${id}`,
  faces: async () =>
    (await filesOf(id)).map(({ file, ...rest }) => ({ key: `sample ${id} ${file}`, font: `sample ${id}`, ...rest })),
});

/** Words in a font of their own, once it can be seen and is there. Until then, and without one, in the usual one. */
export function Sample({ of, children, style }: { of?: Letters; children: ReactNode; style?: CSSProperties }) {
  const box = useRef<HTMLSpanElement>(null);
  const [isMine, setMine] = useState(false);
  const [family, setFamily] = useState<string>();
  useLayoutEffect(() => wait(box.current as HTMLSpanElement, setMine), []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` says which font it is.
  useEffect(() => {
    setFamily(undefined);
    if (!of || !isMine) return;
    let isOver = false;
    const leave: (() => void)[] = [];
    const load = async () => {
      const faces = await of.faces();
      if (isOver) return;
      const worn = faces.map((face) => wear(face));
      leave.push(...worn.map((one) => one.leave));
      const isThere = await Promise.all(worn.map((one) => one.isThere));
      if (!isOver && isThere.includes(true)) setFamily(worn[0]?.family);
    };
    load().catch(() => {});
    return () => {
      isOver = true;
      for (const one of leave) one();
    };
  }, [of?.key, isMine]);
  return (
    <span ref={box} style={{ ...style, fontFamily: family && `${family}, Geist, sans-serif` }}>
      {children}
    </span>
  );
}
