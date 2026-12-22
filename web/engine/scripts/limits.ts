// What a script of a stranger may cost, an effect's as well as a widget's, and how one that hangs is noticed.

/** Milliseconds a script has to be read, and to say what it wants to hear. */
export const LOAD_MS = 50;
export const MEMORY = 8 * 1024 * 1024;
/**
 * Of the sandbox's own. The browser's holds about 30 times as much and has to outlast it: past that, everything in the worker is lost. Tried
 * with a script that calls itself through each thing the language has for that, and with 200,000 brackets in each other.
 */
export const STACK = 32 * 1024;
/** Letters of an answer: of an effect, and of a widget with all its drawings. */
export const [LONGEST, LONGEST_ANSWER] = [1_000_000, 400_000];

/** Milliseconds between two signs of life, how long the worker may be silent, and how long it may take to begin. */
export const [BEAT, SILENCE, PATIENCE] = [200, 500, 10_000];
/** After so many times that nothing came of it, it isn't tried again. */
export const TIMES = 3;
/** Minutes until one that was too much for this PC is tried again. Twice as many each time, and a day at most. */
export const [REST, LONGEST_REST] = [5, 24 * 60];

/** Milliseconds a widget's script has for its view and its drawings. Tried again at once, it has twice as many each time. */
export const VIEW_MS = 20;
/** The share of the time that one of them may take: after one that took long, the next waits as much longer. */
export const MOST_SHARE = 0.05;
/** A view of another shape has its card built again. So many can come at once, and then no more than that in so many milliseconds. */
export const [MOST_BUILDS, BUILDS_IN] = [4, 2000];
/** Elements in a view or in all places of a drawing, how deep they lie in each other, and the places of a drawing. */
export const [MOST_ELEMENTS, DEEPEST, MOST_PLACES] = [400, 12, 80];
