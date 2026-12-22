// What an effect may cost and how much it may draw. An effect is a stranger's script: every number here holds for all of them.

/** Milliseconds a script has for a frame at full speed. A slower pace gives as much more. */
export const SCRIPT_MS = 2;
/** The share of the time that all of them may take, with everything they draw: 6 ms of each frame at full speed. */
export const MOST_SHARE = 0.18;
/**
 * It is judged in pieces of so many milliseconds, over the last two of them and over the last ten, for what works only now and then. The
 * worst piece is left out each time: a PC that stands still for a moment is no effect's doing.
 */
export const JUDGED = 1000;
export const JUDGED_OVER = [2, 10];
/** Minutes until one that was too much for this PC is tried again. Twice as many each time, and a day at most. */
export const [REST, LONGEST_REST] = [5, 24 * 60];
/** Milliseconds a script has to be read, and to say what it wants to hear. */
export const LOAD_MS = 50;
export const MEMORY = 8 * 1024 * 1024;
export const STACK = 256 * 1024;
/** Shapes in a frame, and points in all of its lines. */
export const [MOST_MARKS, MOST_POINTS] = [2000, 8000];
/** What a frame may cost (cost.ts), and what it costs to fill the page once. */
export const [MOST_COST, PAGE_COST] = [3000, 300];
/**
 * Milliseconds for each 1 of that on a PC without a graphics card, on a canvas of so many px. A larger one takes as much longer. The browser
 * draws after a frame is over, so it can't be measured.
 */
export const [COST_MS, COST_PIXELS] = [0.0015, 1_000_000];
/** Letters of an answer. */
export const LONGEST = 1_000_000;
/** px of a layer: a display with more, for its size or its fine px, gets a coarser picture. */
export const MOST_PIXELS = 3840 * 2160;
/** px. What is further out is drawn at the edge of this. */
export const FAR = 8192;
export const [WIDEST_LINE, WIDEST_GLOW] = [400, 12];
export const [MOST_STOPS, MOST_DASHES, DEEPEST] = [8, 8, 8];
/** The pictures of a theme an effect draws with: how many, and px of the longer side. */
export const [MOST_IMAGES, LARGEST_IMAGE] = [16, 2048];
/** What is told of a card's text: where it stands. */
export const MOST_TEXTS = 12;

/** Milliseconds between two signs of life, how long the worker may be silent, and how long it may take to begin. */
export const [BEAT, SILENCE, PATIENCE] = [200, 500, 10_000];
/** After so many times that nothing came of it, it isn't tried again. */
export const TIMES = 3;

/** Frames a second, from full speed to the slowest. Calm begins at the third. */
export const PACES = [30, 20, 15, 10];
/** Of so many frames, this many are too slow or wrong: a single late one is the PC's doing. */
export const [LOOKED_AT, TOO_MANY] = [20, 10];

/**
 * px of the longer side of the page in little, where flashes are judged (turns.js). Stripes thinner than about a 160th of the page that swap places look
 * like an even grey there, and aren't found.
 */
export const LITTLE = 160;
/** Milliseconds until the page in little is moved by a part of a px. */
export const MOVED = 3000;
