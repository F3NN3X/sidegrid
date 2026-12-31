import { type RefObject, useLayoutEffect, useState } from "react";
import type { Size } from "../../engine/grid/place.ts";

/** How large it is inside, in px, now and each time it is another. Undefined until it is there. */
export function useMeasured(box: RefObject<HTMLElement | null>): Size | undefined {
  const [size, setSize] = useState<Size>();
  useLayoutEffect(() => {
    const node = box.current as HTMLElement;
    const look = () => setSize({ width: node.clientWidth, height: node.clientHeight });
    look();
    const observer = new ResizeObserver(look);
    observer.observe(node);
    return () => observer.disconnect();
  }, [box]);
  return size;
}
