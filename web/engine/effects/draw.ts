// Draws the marks of an effect, at the size of the page or in little.
import type { Gradient, Look, Mark, Paint, Rgba } from "./marks";

type Context = OffscreenCanvasRenderingContext2D;

const css = ([red, green, blue, alpha]: Rgba, share: number) => `rgba(${red},${green},${blue},${alpha * share})`;

function gradient(on: Context, { from: [x, y], to: [toX, toY], radial, stops }: Gradient, share: number) {
  const made =
    radial === undefined ? on.createLinearGradient(x, y, toX, toY) : on.createRadialGradient(x, y, 0, x, y, radial);
  for (const [at, color] of stops) made.addColorStop(at, css(color, share));
  return made;
}
const styled = (on: Context, paint: Paint, share: number) =>
  "stops" in paint ? gradient(on, paint, share) : css(paint, share);

/** Fills and lines what is on the way, `scale` times as large as it says. */
function finish(on: Context, look: Look, scale: number) {
  const { fill, stroke, glow, alpha } = look;
  if (glow > 0) {
    const paint = fill ?? stroke;
    on.shadowBlur = glow * scale;
    on.shadowColor = paint ? css("stops" in paint ? paint.stops[0][1] : paint, alpha) : "transparent";
  }
  if (fill) {
    on.fillStyle = styled(on, fill, alpha);
    on.fill();
  }
  if (stroke && look.width > 0) {
    on.strokeStyle = styled(on, stroke, alpha);
    on.lineWidth = look.width;
    on.setLineDash(look.dash);
    on.lineDashOffset = look.phase;
    on.stroke();
  }
  if (glow > 0) on.shadowBlur = 0;
}

function trace(on: Context, points: number[], isCurve: boolean) {
  const end = points.length - 2;
  if (end < 0) return;
  on.moveTo(points[0], points[1]);
  // Round through the middle between each two of them.
  for (let i = 2; i < end && isCurve; i += 2)
    on.quadraticCurveTo(points[i], points[i + 1], (points[i] + points[i + 2]) / 2, (points[i + 1] + points[i + 3]) / 2);
  for (let i = isCurve ? end : 2; i <= end; i += 2) on.lineTo(points[i], points[i + 1]);
}

/** Runs it turned by so many degrees round a point. */
function turned(on: Context, degrees: number, [x, y]: [number, number], run: () => void) {
  if (degrees === 0) return run();
  on.save();
  on.translate(x, y);
  on.rotate(((degrees % 360) * Math.PI) / 180);
  on.translate(-x, -y);
  run();
  on.restore();
}

function image(on: Context, [x, y, w, h]: number[], look: Look, picture: ImageBitmap) {
  on.globalAlpha = look.alpha;
  turned(on, look.turn, [x + w / 2, y + h / 2], () => {
    if (!look.isFlipped) return on.drawImage(picture, x, y, w, h);
    on.save();
    on.translate(x * 2 + w, 0);
    on.scale(-1, 1);
    on.drawImage(picture, x, y, w, h);
    on.restore();
  });
  on.globalAlpha = 1;
}

/** `picture` gives one of the theme's by its name, once it is there. */
export function draw(on: Context, marks: Mark[], scale: number, picture: (name: string) => ImageBitmap | undefined) {
  on.save();
  on.scale(scale, scale);
  [on.lineCap, on.lineJoin] = ["round", "round"];
  // A picture that is drawn smaller looks the same at any size then: what is judged in little is what is shown.
  on.imageSmoothingQuality = "medium";
  let deep = 0;
  for (const mark of marks) {
    if (mark.is === "out") {
      on.restore();
      deep--;
      continue;
    }
    const [x, y, w, h] = mark.at;
    if (mark.is === "in") {
      on.save();
      deep++;
      on.beginPath();
      on.roundRect(x, y, w, h, mark.round);
      on.clip();
      continue;
    }
    const { look } = mark;
    if (mark.is === "image") {
      const found = picture(mark.name ?? "");
      if (found) image(on, mark.at, look, found);
      continue;
    }
    if (!look.fill && !look.stroke) continue;
    const middle: [number, number] = mark.is === "rect" ? [x + w / 2, y + h / 2] : [x, y];
    turned(on, mark.is === "rect" || mark.is === "ellipse" ? look.turn : 0, middle, () => {
      on.beginPath();
      if (mark.is === "rect") look.round > 0 ? on.roundRect(x, y, w, h, look.round) : on.rect(x, y, w, h);
      else if (mark.is === "circle") on.arc(x, y, Math.max(w, 0), 0, Math.PI * 2);
      else if (mark.is === "ellipse") on.ellipse(x, y, Math.max(w, 0), Math.max(h, 0), 0, 0, Math.PI * 2);
      else {
        trace(on, mark.at, mark.is === "curve");
        if (look.isClosed) on.closePath();
      }
      finish(on, look, scale);
    });
  }
  for (; deep > 0; deep--) on.restore();
  on.restore();
}
