// What a rule of the island looks like when it is open: elements as on a card, as large as they have room.
import { Component, type ReactNode, useLayoutEffect, useMemo, useRef } from "react";
import type { Element as Spec } from "../../../formats/types";
import { Element } from "../../element";
import type { Fitter } from "../../fit/fit";
import type { Scope } from "../../scope";

interface Given {
  spec: Spec;
  scope: Scope;
  fitter: Fitter;
  width: number;
  height: number;
}

export function Open({ spec, scope, fitter, width, height }: Given) {
  const body = useRef<HTMLDivElement>(null);
  const own = useMemo(() => {
    const ask = (what: "size" | "again" | "rows") => () => body.current && fitter.ask(body.current, what);
    return scope.to({ reshaped: ask("size"), learnt: ask("size"), added: ask("again"), recount: ask("rows") });
  }, [scope, fitter]);
  const of = useMemo(() => `island ${JSON.stringify(spec)}`, [spec]);
  useLayoutEffect(
    () => fitter.take(body.current as HTMLDivElement, { of, width, height, scale: 1 }),
    [fitter, of, width, height],
  );
  return (
    <div className="body" ref={body} style={{ width, height }}>
      <Element spec={spec} scope={own} />
      <p className="too-small">Too small</p>
    </div>
  );
}

/** What can't be drawn says what the rule says when it is closed. */
export class Guard extends Component<{ instead: ReactNode; children: ReactNode }, { isWrong: boolean }> {
  state = { isWrong: false };
  static getDerivedStateFromError = () => ({ isWrong: true });
  componentDidCatch(error: unknown) {
    console.error("What the island opens can't be drawn:", error);
  }
  render() {
    return this.state.isWrong ? this.props.instead : this.props.children;
  }
}
