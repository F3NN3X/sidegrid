// A key that types. It does so when the finger comes down, so nobody who types fast loses a letter, and with `goesOn` again and again for as
// long as the finger stays. No React.
import { type Fingers, type Press, pressed, type Touched } from "../actions/fingers";

/** Milliseconds until a key that stays down goes on, and between two then. */
const [WAITS, AGAIN] = [450, 70];
/** A finger that bounces: so soon after it came, or after it was lifted. */
const [BOUNCE, LIFTED] = [80, 40];

export class Stroke implements Touched {
  does: () => void;
  readonly #node: Element;
  readonly #fingers: Fingers;
  readonly #goesOn: boolean;
  #came = Number.NEGATIVE_INFINITY;
  #went = Number.NEGATIVE_INFINITY;

  constructor(node: Element, fingers: Fingers, does: () => void, goesOn: boolean) {
    [this.#node, this.#fingers, this.does, this.#goesOn] = [node, fingers, does, goesOn];
  }

  start(): Press | undefined {
    const { came } = this.#fingers;
    const isSoon = (since: number, least: number) => since >= 0 && since < least;
    if (isSoon(came - this.#came, BOUNCE) || isSoon(came - this.#went, LIFTED)) return undefined;
    this.#came = came;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const again = () => {
      this.does();
      timer = setTimeout(again, AGAIN);
    };
    this.does();
    pressed(this.#node, true);
    if (this.#goesOn) timer = setTimeout(again, WAITS);
    return {
      // It typed already, so this finger turns no page.
      isUsed: () => true,
      // Where it goes from there changes nothing.
      move: () => true,
      end: (how) => {
        clearTimeout(timer);
        if (how === "up") this.#went = this.#fingers.went;
        pressed(this.#node, false);
      },
    };
  }
}

/** For the ref of a key that types. */
export function types(fingers: Fingers, does: () => void, goesOn = false) {
  return (node: Element | null) => (node ? fingers.add(node, new Stroke(node, fingers, does, goesOn)) : undefined);
}
