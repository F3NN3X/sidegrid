// One card: its widget's elements, or why it can't be drawn, said in its own place while the rest of the page goes on.
import { Component, memo, type ReactNode, useCallback, useLayoutEffect, useMemo, useRef } from "react";
import type { Widget, WireUnits } from "../formats/types";
import { CardError, Element } from "./element";
import type { Box } from "./grid/place";
import { Scope, type Shared } from "./scope";
import type { Known } from "./values/known";
import { Names, type Placed } from "./values/names";

/** What a card is made of. Each is another object only when it says something else, and then the card is built again. */
interface Given {
  card: Placed;
  widget?: Widget;
  /** Why its widget isn't there. */
  gone?: string;
  units: WireUnits;
  shared: Shared;
  /** Is another one for all cards: a card is built again only when that says something else of a value it reads. */
  known: Known;
}

interface Guarded extends Given {
  children: (failed: (error: unknown) => void) => ReactNode;
}
interface Failed {
  error?: unknown;
  /** What it was made of then. With anything else it is tried again. */
  of: unknown[];
}
const madeOf = ({ card, widget, gone, units, shared, known }: Given) => [card, widget, gone, units, shared, known];

class Guard extends Component<Guarded, Failed> {
  state: Failed = { of: madeOf(this.props) };
  static getDerivedStateFromError = (error: unknown) => ({ error });
  static getDerivedStateFromProps(props: Guarded, { of }: Failed): Failed | null {
    const now = madeOf(props);
    return now.every((one, i) => one === of[i]) ? null : { error: undefined, of: now };
  }
  failed = (error: unknown) => {
    console.error(`The card ${this.props.card.id} can't be drawn:`, error);
    this.setState({ error });
  };
  render() {
    const { error } = this.state;
    if (error === undefined) return this.props.children(this.failed);
    return <Trouble say={error instanceof CardError ? error.message : "This card can't be drawn."} />;
  }
}

const Trouble = ({ say }: { say: string }) => (
  <div className="trouble">
    <p>{say}</p>
  </div>
);

type Told = ConstructorParameters<typeof Scope>[2];

/** The card for its elements: the same one until it has to be built again. */
function useScope({ card, widget, units, known, shared }: Given & { widget: Widget }, told: Told): Scope {
  // What the widget remembers stays as long as the widget is there, also when its settings are others.
  const my = useMemo(() => new Map<string, unknown>(Object.entries(widget.my ?? {})), [widget]);
  const last = useRef<{ scope: Scope; of: unknown[] }>(undefined);
  const of = [card, widget, units, shared, told, my];
  const before = last.current;
  if (before?.of.every((one, i) => one === of[i]) && before.scope.names.takes(known)) return before.scope;
  const scope = new Scope({ card, names: new Names(card, widget, known, my), my, units }, shared, told);
  last.current = { scope, of };
  return scope;
}

function Body({ failed, ...given }: Given & { failed: (error: unknown) => void }) {
  const { card, widget, gone, shared } = given;
  if (gone || !widget) throw new CardError(gone ?? `${card.widget} is gone.`);
  if (!widget.view) throw new CardError("This widget is drawn by a script, which can't run yet.");
  const body = useRef<HTMLDivElement>(null);
  const { fitter } = shared;
  const reshaped = useCallback(() => {
    if (body.current) fitter.ask(body.current);
  }, [fitter]);
  const told = useMemo(() => ({ failed, reshaped }), [failed, reshaped]);
  const scope = useScope({ ...given, widget }, told);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another scope is another card.
  useLayoutEffect(reshaped, [scope]);
  return (
    <div className="body" ref={body}>
      <Element spec={widget.view} scope={scope} />
    </div>
  );
}

export const Card = memo(function Card({ box, floats, ...given }: Given & { box: Box; floats: boolean }) {
  const node = useRef<HTMLElement>(null);
  const { width, height } = box;
  const { fitter } = given.shared;
  // biome-ignore lint/correctness/useExhaustiveDependencies: another size of the card is another size for what is in it.
  useLayoutEffect(() => {
    const body = node.current?.querySelector<HTMLElement>(".body");
    if (body) fitter.ask(body);
  }, [width, height, fitter]);
  return (
    <section
      className="card"
      data-part="card"
      data-card={given.card.id}
      data-floats={floats ? "" : undefined}
      style={box}
      ref={node}
    >
      <Guard {...given}>{(failed) => <Body {...given} failed={failed} />}</Guard>
    </section>
  );
});
