// A panel over the page, with the app's own title and close, in the theme's surface of a card. A touch beside it closes it too.
import { type ReactNode, useEffect, useMemo, useRef } from "react";
import { createPortal } from "react-dom";
import type { Deed } from "../actions/key";
import { DONE } from "../actions/run";
import { touches } from "../actions/use";
import { Icon } from "../icons/icon";
import type { Scope } from "../scope";

const deed = (run: () => void): Deed => ({
  run: async () => {
    run();
    return DONE;
  },
});

/** The line at the top: a title, and the key that closes it. */
export function Head({ title, close, scope }: { title?: ReactNode; close: () => void; scope: Scope }) {
  const ref = useMemo(() => touches(scope.fingers, { tap: () => deed(close) }), [scope, close]);
  return (
    <div className="panel-head">
      {title}
      <button type="button" className="close" aria-label="Close" ref={ref}>
        <Icon name="close" scope={scope} />
      </button>
    </div>
  );
}

interface Given {
  title?: ReactNode;
  /** What a screen reader calls it. */
  name: string;
  close: () => void;
  scope: Scope;
  /** As wide and high as this. Left out: as what is in it. */
  size?: { width: number; height: number };
  /** It takes the whole page, for what is much. */
  isLarge?: boolean;
  children: ReactNode;
}

export function Panel({ title, name, close, scope, size, isLarge, children }: Given) {
  const node = useRef<HTMLDivElement>(null);
  const beside = useMemo(() => touches(scope.fingers, { tap: () => deed(close) }), [scope, close]);
  useEffect(() => {
    // Whoever came here with the keyboard goes on in it, and back to where they were.
    const root = node.current?.getRootNode() as ShadowRoot | undefined;
    const before = root?.activeElement as HTMLElement | null | undefined;
    if (before) node.current?.querySelector<HTMLElement>(".close")?.focus({ preventScroll: true });
    return () => {
      if (before?.isConnected) before.focus({ preventScroll: true });
    };
  }, []);
  const { host } = scope.opened;
  if (!host) return null;
  return createPortal(
    <>
      <div className="beside" ref={beside} />
      <div
        className="panel"
        role="dialog"
        aria-label={name}
        data-part="card"
        data-of={scope.card.id}
        data-large={isLarge ? "" : undefined}
        style={size}
        ref={node}
      >
        <Head title={title} close={close} scope={scope} />
        {children}
      </div>
    </>,
    host,
  );
}
