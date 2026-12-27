// Many cards that each go their own way, and still all in step: every one of them writes, then every one of them reads. So the browser lays
// the page out once a step, and not once a card.

/** Goes from writing to reading, and from reading to writing, each time it gives something. It begins with writing. */
export type Steps = Generator<void, void>;

/** No card needs as many, also not one that is looked at a few times: see find in card.ts. One that does would go on for ever. */
const MOST = 560;
/** Milliseconds one card may use by itself while the others wait for it, and when it goes on alone. */
const [LONGEST, ALONE] = [150, 3000];

export interface Going {
  steps: Steps;
  /** Called when it is left out, with why. */
  failed: (error: unknown) => void;
  /** Called when the others wait for it no longer. It has got somewhere, and goes on from there by itself. */
  late?: () => void;
}

function go(one: Going & { used: number }, now: () => number): boolean {
  const start = now();
  try {
    if (one.steps.next().done) return false;
    one.used += now() - start;
    const longest = one.late ? LONGEST : ALONE;
    if (one.used <= longest) return true;
    if (!one.late) throw new Error(`it takes longer than ${longest} ms`);
    one.late();
    return false;
  } catch (error) {
    one.failed(error);
    return false;
  }
}

/**
 * Takes them all to their end. One that throws, takes too long or doesn't end is left out by itself. `settle` has the page laid out before
 * the first of them reads, so that isn't on that one's time.
 */
export function inStep(all: Going[], settle: () => void, now = () => performance.now()) {
  let going = all.map((one) => ({ ...one, used: 0 }));
  for (let step = 0; going.length > 0; step++) {
    if (step === MOST) for (const one of going) one.failed(new Error("it doesn't come to an end"));
    if (step === MOST) return;
    if (step % 2 === 1) settle();
    going = going.filter((one) => go(one, now));
  }
}
