// About how full the main value of each card is, for the effects: the first number on it that has a scale. An effect never gets the value.

/** So coarse is what an effect is told, from 0 to 1. */
const STEP = 0.05;

interface Load {
  /** The value it is of. */
  name: string;
  told: number;
}

export class Loads {
  readonly #cards = new Map<string, Load>();
  /** Hears that a card is fuller or emptier than it was told before. */
  heard: ((card: string, isUp: boolean) => void) | undefined;

  /** A value on the card was read: how full it is, from 0 to 1. */
  read(card: string, name: string, share: number) {
    const load = this.#cards.get(card);
    if (!load) this.#cards.set(card, { name, told: coarse(share) });
    else if (load.name === name && Math.abs(share - load.told) >= STEP) {
      const isUp = share > load.told;
      load.told = coarse(share);
      this.heard?.(card, isUp);
    }
  }

  of = (card: string): number => this.#cards.get(card)?.told ?? 0;

  /** The card is built again, or gone. */
  forget(card: string) {
    this.#cards.delete(card);
  }
}

const coarse = (share: number) => Math.round(Math.round(share / STEP) * STEP * 100) / 100;
