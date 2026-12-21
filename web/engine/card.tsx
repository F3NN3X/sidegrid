// One card: its widget's elements, or why it can't be drawn, said in its own place while the rest of the page goes on.
import { Component, memo, type ReactNode, useLayoutEffect, useMemo, useRef } from "react";
import type { Element as Spec, Widget, WireUnits } from "../formats/types";
import { arrange, headingOf } from "./arrange";
import { CardError, Element, While } from "./element";
import { Line } from "./elements/text/text";
import type { Box } from "./grid/place";
import { Scope, type Shared, type Told } from "./scope";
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

/**
 * The place of a card. It is still there when its card has gone: what a card throws while it is taken away goes past everything that goes
 * with it, and with nobody there to hold it React would take the whole page along.
 */
export class Place extends Component<{ children: ReactNode }, { gone?: unknown }> {
  state = {};
  static getDerivedStateFromError = (gone: unknown) => ({ gone });
  componentDidCatch(error: unknown) {
    console.error("A card can't be taken away as it should:", error);
  }
  render() {
    return this.props.children;
  }
}

const Trouble = ({ say }: { say: string }) => (
  <div className="trouble">
    <p>{say}</p>
  </div>
);

type Whole = Given & { widget: Widget; box: Room };
type Room = Pick<Box, "width" | "height">;

/** The names of a card, and what its widget remembers: the same ones until it has to be built again. */
function useNames({ card, widget, known, shared }: Whole): { names: Names; my: Map<string, unknown> } {
  // What the widget remembers stays as long as the widget is there, also when its settings are others.
  const my = useMemo(() => new Map<string, unknown>(Object.entries(widget.my ?? {})), [widget]);
  const last = useRef<{ names: Names; my: Map<string, unknown>; of: unknown[] }>(undefined);
  const of = [card, widget, shared, my];
  const before = last.current;
  if (before?.of.every((one, i) => one === of[i]) && before.names.takes(known)) return before;
  last.current = { names: Names.of(card, widget, known, my, shared.stats), my, of };
  return last.current;
}

/** What stands at the top of a card with a title of its own whose widget has no line for one. */
function titled(view: Spec, card: Placed): Spec {
  return card.title && !headingOf(view) ? { col: [{ heading: card.title }, view] } : view;
}

/** Which arrangement it has in this room, and the card as its elements see it. */
function useArranged(whole: Whole, told: Told): { scope: Scope; view: Spec; name: string } {
  const { card, widget, units, shared, box } = whole;
  const { names, my } = useNames(whole);
  const found = shared.readers.once((look) => arrange(widget, card, box, names, look));
  if (!found) throw new CardError("This widget has nothing to show.");
  const { spec, name } = found;
  const view = useMemo(() => titled(spec, card), [spec, card]);
  const scope = useMemo(
    () => new Scope({ card, names, my, units, heading: headingOf(view) }, shared, told),
    [card, names, my, units, view, shared, told],
  );
  return { scope, view, name };
}

/** What is said until there is something to show. */
function Idle({ widget: { idle, hint, title }, scope }: { widget: Widget; scope: Scope }) {
  return (
    <div className="idle">
      <Line part="text" template={idle ?? title} lines={3} scope={scope} />
      {hint && <Line part="label" template={hint} lines={3} scope={scope} />}
    </div>
  );
}

function Body({ failed, ...given }: Given & { box: Room; failed: (error: unknown) => void }) {
  const { card, widget, gone, shared, box } = given;
  if (gone || !widget) throw new CardError(gone ?? `${card.widget} is gone.`);
  if (!widget.view) throw new CardError("This widget is drawn by a script, which can't run yet.");
  const body = useRef<HTMLDivElement>(null);
  const { fitter } = shared;
  const told = useMemo<Told>(() => {
    const ask = (what: Parameters<typeof fitter.ask>[1]) => () => {
      if (body.current) fitter.ask(body.current, what);
    };
    return { failed, reshaped: ask("size"), learnt: ask("size"), added: ask("again"), recount: ask("rows") };
  }, [failed, fitter]);
  const { scope, view, name } = useArranged({ ...given, widget }, told);
  const { width, height } = box;
  // biome-ignore lint/correctness/useExhaustiveDependencies: another scope is another card.
  useLayoutEffect(() => {
    const of = `${JSON.stringify(card)} ${name} ${versionOf(widget)}`;
    const { min } = widget.size ?? {};
    return fitter.take(body.current as HTMLDivElement, { of, width, height, scale: card.scale ?? 1, min });
  }, [scope, width, height, fitter]);
  const whole = <Element key={name} spec={view} scope={scope} />;
  return (
    <div className="body" ref={body}>
      {widget.needs === undefined ? (
        whole
      ) : (
        <While when={widget.needs} scope={scope} instead={<Idle widget={widget} scope={scope} />}>
          {whole}
        </While>
      )}
      <p className="too-small">Too small</p>
    </div>
  );
}

const versions = new WeakMap<Widget, number>();
let last = 0;
/** A number for each widget there is. One that was changed is another. */
function versionOf(widget: Widget): number {
  const known = versions.get(widget) ?? ++last;
  versions.set(widget, known);
  return known;
}

/** How solid a card is, and the colours it has for itself. */
export interface Dress {
  opacity?: number;
  /** The number of its sheet: see ownColors in theme/classic.ts. */
  colors?: number;
}

export const Card = memo(function Card({ floats, dress, ...given }: CardProps) {
  const { box } = given;
  const solid = dress.opacity === undefined ? undefined : { "--solid": `${dress.opacity}%` };
  return (
    <section
      className="card"
      data-part="card"
      data-card={given.card.id}
      data-floats={floats ? "" : undefined}
      data-colors={dress.colors}
      style={{ ...box, ...solid }}
    >
      <Guard {...given}>{(failed) => <Body {...given} failed={failed} />}</Guard>
    </section>
  );
});
type CardProps = Given & { box: Box; floats: boolean; dress: Dress };
