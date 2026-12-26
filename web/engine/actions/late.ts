// A quick second touch can ask for what the first one only just sent for: the month after a month that hasn't come yet. It waits for that,
// and those after it wait for it, so each of them counts.
import type { Scope } from "../scope";
import { pieces } from "../values/names";

type Word = string | number | boolean;
type Words = Record<string, Word>;

/** So many ms after something was remembered a value can still be on its way. After that nobody knows it. */
const PATIENCE = 2000;

/** One touch: what it has remembered, and on which part of the card. */
interface Touch {
  words: Words;
  scope: Scope;
  remember: (words: Words) => boolean;
}

interface Late {
  /** When something was remembered last. */
  at: number;
  all: Touch[];
  stop?: () => void;
  timer?: ReturnType<typeof setTimeout>;
}
/** Of each card, by its memory: its rows have the same one, and what they do waits in one line. */
const cards = new WeakMap<object, Late>();

const nameIn = (word: Word) => {
  const [only, ...more] = typeof word === "string" && word.includes("{") ? pieces(word) : [];
  return more.length === 0 && typeof only === "object" && !/:| of /.test(only.name) ? only.name : undefined;
};

/** Whether nobody has said yet what one of these is. That there is nothing is said too. */
const isAhead = ({ words, scope }: Touch): boolean =>
  Object.values(words).some((word) => {
    const name = nameIn(word);
    return name && scope.now((look) => !scope.names.isSaid(scope.names.whole(name)(look), look));
  });

function end(late: Late) {
  late.stop?.();
  clearTimeout(late.timer);
  late.stop = undefined;
  late.all = [];
}

/** Does those that can be done by now, in their turn, and waits for the next one. */
function go(late: Late) {
  late.stop?.();
  late.stop = undefined;
  for (let next = late.all[0]; next && !isAhead(next); next = late.all[0]) {
    late.all.shift();
    if (next.remember(next.words)) late.at = Date.now();
  }
  const [next] = late.all;
  if (!next) return end(late);
  clearTimeout(late.timer);
  late.timer = setTimeout(end, PATIENCE, late);
  const reads = Object.values(next.words).flatMap((word) => {
    const name = nameIn(word);
    return name ? [next.scope.raw(name)] : [];
  });
  let isFirst = true;
  late.stop = next.scope.add((look) => {
    for (const read of reads) read(look);
    if (!isFirst) queueMicrotask(() => late.stop && go(late));
    isFirst = false;
  });
}

/**
 * Remembers these now, or once it is their turn. `mayWait`: nothing else comes after it that would be done before. False: nobody knows what
 * they are.
 */
export function rememberIn(touch: Touch, mayWait: boolean): boolean {
  const { memory } = touch.scope;
  const late = cards.get(memory) ?? { at: Number.NEGATIVE_INFINITY, all: [] };
  cards.set(memory, late);
  const isWaiting = late.all.length > 0;
  if (mayWait && (isWaiting || (Date.now() - late.at < PATIENCE && isAhead(touch)))) {
    late.all.push(touch);
    if (!isWaiting) go(late);
    return true;
  }
  if (!touch.remember(touch.words)) return false;
  // Those that still wait are older than this one.
  end(late);
  late.at = Date.now();
  return true;
}
