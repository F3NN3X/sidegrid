// What is known of the values on a stage: what each is, and which of them its screen may ask for.
import type { Info } from "./reading";

/** What can be filled into a name: the server takes no other. */
const PART = /^[^\s*,{}@]+$/;

export class Known {
  readonly #infos: ReadonlyMap<string, Info>;
  readonly #names: ReadonlySet<string>;
  /** Names with a * for a part that is only known while it runs, taken apart. */
  readonly #open: string[][];

  /** `values` is what the server says the screen may ask for. */
  constructor(infos: ReadonlyMap<string, Info>, values: readonly string[]) {
    this.#infos = infos;
    this.#names = new Set(values.filter((name) => !name.includes("*")));
    this.#open = values.filter((name) => name.includes("*")).map((name) => name.split("."));
  }

  info = (name: string) => this.#infos.get(name);

  /** Whether the server gives it. A name that is made of a setting or of another value can be anything. */
  may(name: string): boolean {
    if (this.#names.has(name)) return true;
    const parts = name.split(".");
    const fits = (part: string, i: number) => part === parts[i] || (part === "*" && PART.test(parts[i]));
    return this.#open.some((open) => open.length === parts.length && open.every(fits));
  }
}
