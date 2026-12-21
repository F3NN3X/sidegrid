// Values that are there, and that nobody has said anything of yet, such as a sensor that came later than the page.

/** Milliseconds between two times that it's asked, at least, and at most when that never helps. */
const [LEAST, MOST] = [5000, 300_000];

/** Asks what there is to know when a name is wondered about, and again after a longer wait each time, until `ask` gives that name. */
export function seldom(ask: () => Promise<string[]>) {
  const unknown = new Set<string>();
  let [last, wait] = [Number.NEGATIVE_INFINITY, 0];
  let timer: ReturnType<typeof setTimeout> | undefined;
  let isOver = false;

  const plan = () => {
    clearTimeout(timer);
    if (unknown.size > 0 && !isOver) timer = setTimeout(run, Math.max(last + wait - Date.now(), 0));
  };
  const run = async () => {
    last = Date.now();
    wait = Math.min(Math.max(wait * 2, LEAST), MOST);
    for (const name of await ask()) unknown.delete(name);
    plan();
  };
  return {
    wonder(name: string) {
      if (unknown.has(name)) return;
      unknown.add(name);
      wait = Math.min(wait, LEAST);
      plan();
    },
    stop() {
      isOver = true;
      clearTimeout(timer);
    },
  };
}
