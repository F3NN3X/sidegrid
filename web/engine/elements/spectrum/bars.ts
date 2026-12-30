// Sound by pitch on one canvas. A frame is a few paths on it: nothing is laid out, no node is made, and nothing is drawn while
// nobody can see it or while it would look the same.
import type { ElementStyles, SoundColoring, SoundEnds, SoundGlow, SoundLine, SoundStyle } from "../../../formats/types";
import type { Palette } from "../../theme/colors";
import { within } from "../../theme/paint";
import { Drawing, Follower, FRAME, soonest } from "../sound/follow";
import { DRAW, type Drawn } from "./draw";
import { STEP as PASSES, Past } from "./past";
import { type Lately, PLAIN, placed, type Shape, shaped } from "./shape";
import { type Tones, tonesOf } from "./tones";

type Style = NonNullable<ElementStyles["spectrum"]>;

/** The fewest bars there are when nobody says how many. */
const FEWEST = 6;
/** A mark of the theme's falls at once, in seconds: this is as good as none and still one. */
const SOON = 0.001;
/** How often a boost goes on while the sound stays the same, in ms: as often as readings come. */
const AGAIN = 50;
/** Of the place of a bar at most this much is left free, when there are more bars than there is room for. */
const MOST_GAP = 0.35;

/** Of the place of a bar this much is left free. */
export const SPACES = { none: 0, narrow: 0.15, medium: 0.35, wide: 0.6 };
/** In px. */
export const LINES: Record<SoundLine, number> = { thin: 1, medium: 2.5, thick: 5 };
/** How far the light reaches, in px. */
const GLOWS: Record<SoundGlow, number> = { none: 0, soft: 4, strong: 9 };
/** So many px across are one spoke, or one moment that has gone by, and how many of them there are. */
const [SPOKE, FEWEST_SPOKES, MOST_SPOKES] = [3.75, 8, 64];
const [MOMENT, FEWEST_MOMENTS, MOST_MOMENTS] = [5, 8, 200];

/** What a widget says of the drawing, in the place of the theme. */
export interface OwnLook {
  style?: SoundStyle;
  ends?: SoundEnds;
  /** Without it a line is as the theme has it. */
  smooth?: boolean;
  space?: keyof typeof SPACES;
  line?: SoundLine;
  from?: "foot" | "top" | "left";
  coloring?: SoundColoring;
  /** A role, for the marks. */
  marks?: string;
  glow?: SoundGlow;
  /** In per cent. */
  opacity?: number;
  /** In per cent of the height. */
  rest?: number;
  /** In px. */
  fade?: number;
}

/** These cost the most to draw, so there are so many ms between two drawings, as with a meter: readings come only every 50. */
const [SPARED, SPARE] = [new Set<SoundStyle>(["wave", "radial", "blob"]), 26];

/** Those that can grow from another side, that are seen in silence too, and that have no ends that could fade out. */
const TURNED = new Set<SoundStyle>(["bars", "segments", "dots", "line", "mirror"]);
const RESTING = new Set<SoundStyle>(["bars", "segments", "dots", "mirror", "radial", "scroll"]);
const ENDLESS = new Set<SoundStyle>(["radial", "blob"]);
/** Where it grows from now: what a style has no use for does nothing. */
export const fromOf = (style: SoundStyle, from: OwnLook["from"]) => (TURNED.has(style) ? from : undefined);

/** How a widget has the sound shown. */
export interface How {
  shape: Shape;
  /** Seconds. Without a hold the theme says whether there are marks. */
  rise: number;
  fall: number;
  hold?: number;
  /** With less movement a mark goes at once when its time is over. */
  drops?: boolean;
  /** How many bars. Undefined: as many as there is room for. */
  count?: number;
  look?: OwnLook;
}
export const AS_IT_COMES: How = { shape: PLAIN, rise: 0, fall: 0 };

/** As many as fit, each so many px wide. */
const fitting = (room: number, each: number, fewest: number, most: number) =>
  Math.min(Math.max(Math.floor(room / each), fewest), most);

export class Bars {
  readonly #canvas: HTMLCanvasElement;
  #style: Style = {};
  #palette: Palette = {};
  #bands: number[] = [];
  #how = AS_IT_COMES;
  #said = "";
  /** How high each band is to be, and each bar on its way there. */
  #levels: number[] = [];
  #bars: Follower[] = [];
  readonly #lately: Lately = { highest: 0 };
  readonly #past = new Past();
  #runs = false;
  #isAway = false;
  readonly #drawing = new Drawing((now) => this.#draw(now));
  #size: [number, number] = [0, 0];
  /** So many px of the canvas are one of the page. On another monitor it is another one, and the canvas is as it was made. */
  #scale = 1;
  /** Its colours, read from the sheet once for a theme and a size, and how its two ends fade out. */
  #tones: Tones | undefined;
  #fade: { edge: number; first: CanvasGradient; last: CanvasGradient } | undefined;
  /** What is drawn, filled again for each frame. */
  readonly #shown: number[] = [];
  readonly #marks: number[] = [];

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
  }

  size(width: number, height: number) {
    const scale = window.devicePixelRatio || 1;
    [this.#size, this.#scale] = [[width, height], scale];
    this.#canvas.width = Math.round(width * scale);
    this.#canvas.height = Math.round(height * scale);
    this.#tones = undefined;
    this.draw();
  }

  wear(style: Style, palette: Palette = {}) {
    [this.#style, this.#palette] = [style, palette];
    this.#tones = undefined;
    this.draw();
  }

  /** Another scale, another way to move or another drawing. */
  go(how: How) {
    const said = JSON.stringify(how);
    if (said === this.#said) return;
    [this.#how, this.#said] = [how, said];
    this.#tones = undefined;
    this.#shape();
    this.draw();
  }

  show(value: unknown) {
    const bands = Array.isArray(value) ? value.map((one) => (typeof one === "number" ? one : 0)) : [];
    if (bands.length === this.#bands.length && bands.every((one, i) => one === this.#bands[i])) return;
    this.#bands = bands;
    if (this.#isAway) return;
    this.#shape();
    this.#tell(performance.now());
    // What runs by comes to it by itself.
    if (!this.#runs) this.#drawing.wake();
  }

  #shape() {
    this.#levels = shaped(this.#bands, this.#how.shape, this.#lately, performance.now());
  }

  #tell(now: number) {
    placed(this.#levels, this.#bars.length).forEach((level, i) => {
      this.#bars[i].tell(level, now);
    });
  }

  /** The display is dark, or something covers the card: nothing is drawn then. After it comes what it is by then. */
  away(isAway: boolean) {
    if (isAway === this.#isAway) return;
    this.#isAway = isAway;
    if (isAway) return this.#drawing.close();
    this.#shape();
    this.draw();
  }

  /** Draws it now, whatever of it is another. */
  draw() {
    this.#drawing.now();
  }

  close() {
    this.#drawing.close();
  }

  /** As many as there are bars. New ones are at once where they belong. */
  #have(count: number, now: number) {
    if (this.#bars.length !== count) this.#bars = Array.from({ length: count }, () => new Follower());
    this.#tell(now);
  }

  /** How it is drawn now. With less movement nothing runs by: the bars are there instead. */
  get #drawn(): SoundStyle {
    const style = this.#how.look?.style ?? this.#style.style ?? "bars";
    return style === "scroll" && this.#how.drops ? "bars" : style;
  }

  /** The colours and the light, and how it fades out. Only for another theme, size or look. */
  #dress(context: CanvasRenderingContext2D, style: SoundStyle, size: [number, number]): Tones {
    const {
      coloring = this.#style.coloring,
      marks,
      glow = this.#style.glow,
      opacity = 100,
      fade = 0,
    } = this.#how.look ?? {};
    const [theme, palette] = [this.#style, this.#palette];
    const tones = tonesOf(this.#canvas, context, { theme, palette, style, coloring, marks, size });
    const light = GLOWS[glow ?? "none"] ?? 0;
    // The browser lights the whole canvas at once, which costs less than a shadow for each bar.
    this.#canvas.style.filter = light > 0 ? `drop-shadow(0 0 ${light}px ${tones.glow})` : "";
    this.#canvas.style.opacity = opacity < 100 ? String(opacity / 100) : "";
    const edge = ENDLESS.has(style) ? 0 : Math.min(fade, size[0] / 2);
    const out = (from: number, to: number) => {
      const made = context.createLinearGradient(from, 0, to, 0);
      made.addColorStop(0, "#000");
      made.addColorStop(1, "transparent");
      return made;
    };
    this.#fade = edge > 0 ? { edge, first: out(0, edge), last: out(size[0], size[0] - edge) } : undefined;
    this.#tones = tones;
    return tones;
  }

  #count(style: SoundStyle, width: number, height: number, each: number): number {
    if (style === "scroll") return fitting(width, MOMENT, FEWEST_MOMENTS, MOST_MOMENTS);
    // It has a few bulges, and takes all there is for them.
    if (style === "blob") return Math.max(this.#bands.length, FEWEST);
    if (this.#how.count !== undefined) return this.#how.count;
    if (style === "radial") return fitting(Math.min(width, height), SPOKE, FEWEST_SPOKES, MOST_SPOKES);
    // A curve has all there is, however wide it is.
    if (style === "wave") return Math.max(this.#bands.length, FEWEST);
    return fitting(width, each, FEWEST, Math.max(this.#bands.length, 32));
  }

  #draw(now: number): number | undefined {
    const context = this.#canvas.getContext("2d");
    this.#runs = false;
    if (!context || this.#size[0] < 1 || this.#size[1] < 1 || document.hidden || this.#isAway) return undefined;
    const { look = {}, shape, hold, rise, fall, drops } = this.#how;
    const { space, line = this.#style.line, ends = this.#style.ends } = look;
    const style = this.#drawn;
    const from = fromOf(style, look.from);
    const rest = RESTING.has(style) ? (look.rest ?? 0) : 0;
    this.#drawing.least = SPARED.has(style) ? SPARE : FRAME;
    // On its side it is drawn as if it stood, and turned.
    const [width, height] = from === "left" ? [this.#size[1], this.#size[0]] : this.#size;
    const scale = this.#scale;
    if (from === "left") context.setTransform(0, scale, -scale, 0, height * scale, 0);
    else if (from === "top") context.setTransform(scale, 0, 0, -scale, 0, height * scale);
    else context.setTransform(scale, 0, 0, scale, 0, 0);
    const tones = this.#tones ?? this.#dress(context, style, [width, height]);

    const wanted = within(this.#style.gap ?? 3, 0, 30) ?? 3;
    const wide = within(this.#style.width ?? 14, 1, 60) ?? 14;
    const count = this.#count(style, width, height, wide + wanted);
    const pitch = width / count;
    const isRoomy = this.#how.count === undefined && style !== "scroll" && style !== "radial";
    const gap = space !== undefined ? pitch * SPACES[space] : isRoomy ? wanted : Math.min(wanted, pitch * MOST_GAP);

    const isBoosting = shape.isBoosted && this.#levels.some((level) => level > 0);
    if (isBoosting && !this.#lately.rests) this.#shape();
    // What runs by has no bars that rise and fall.
    this.#have(style === "scroll" ? 0 : count, now);
    // A theme's marks fall as the readings come, and ask for no frame of their own.
    const isMarked = hold === undefined ? this.#style.peak === true : hold > 0;
    const isStill = hold === undefined && rise === 0 && fall === 0;
    const moves = { rise, fall, hold: isMarked ? (hold ?? SOON) : 0, drops: hold !== undefined && drops };
    const [least, bars] = [rest / 100, this.#bars];
    let next: number | undefined;
    let isSilent = true;
    this.#shown.length = this.#marks.length = bars.length;
    bars.forEach((one, i) => {
      const asks = one.step(now, moves);
      if (asks !== undefined) next = Math.min(next ?? asks, asks);
      if (one.level !== 0) isSilent = false;
      this.#shown[i] = Math.max(one.level, least);
    });
    // Silence holds nothing up where no frame would come to let it fall.
    if (isStill && isSilent) for (const one of bars) one.mark = 0;
    bars.forEach((one, i) => {
      this.#marks[i] = one.mark;
    });
    let after = soonest([isStill ? undefined : next, isBoosting && !this.#lately.rests ? AGAIN : undefined]);
    let marks = isMarked ? this.#marks : undefined;
    if (style === "scroll") {
      this.#runs = this.#past.on(now, this.#levels, count);
      this.#past.into(this.#shown, count, least);
      [marks, after] = [undefined, this.#runs ? PASSES : undefined];
    }

    context.clearRect(0, 0, width, height);
    context.globalAlpha = 1;
    const drawn: Drawn = {
      width,
      height,
      levels: this.#shown,
      marks,
      pitch,
      bar: Math.max(pitch - gap, 1),
      ends,
      isSmooth: look.smooth === true || this.#style.smooth === true,
      thick: line ? (LINES[line] ?? 2) : Math.min(within(this.#style.width ?? 2, 1, 60) ?? 2, 4),
      hasOff: this.#style.off !== undefined && style !== "scroll",
      tones,
    };
    // A word of a theme for a later version is drawn as bars.
    (DRAW[style] ?? DRAW.bars)(context, drawn);
    if (this.#fade) {
      context.globalCompositeOperation = "destination-out";
      const { edge, first, last } = this.#fade;
      context.fillStyle = first;
      context.fillRect(0, 0, edge, height);
      context.fillStyle = last;
      context.fillRect(width - edge, 0, edge, height);
      context.globalCompositeOperation = "source-over";
    }
    return after;
  }
}
