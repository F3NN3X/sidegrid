// The harness of an effect check, in a module of its own: it imports the effect, which has no way to reach what is in here.
// It stands in for what the app gives an effect (fx and g): it counts what is drawn and paints it into a small grid of light, as the
// lab does, to judge whether the picture flashes. It uses only what the guard module kept, and answers with a text it builds
// itself, so nothing the effect changes can change the answer.
import { K } from 'guard.js';
import effect from 'effect.js';
const { Arr, Prox, Err, Num, Str, create, freeze, isArray, hasOwn, indexOf, slice, charCodeAt, fromCharCode, floor, ceil, max, min, abs, hypot, cos, sin, PI, Inf } = K;
const WIDE = 24, HIGH = 14, CELLS = WIDE * HIGH, DT = 1000 / 30, MOST = 50;
const SIZE = { w: 1280, h: 720 };
const clamp = (v, low, high) => max(low, min(high, v));
const num = (v) => { const n = Num(v); return n === n && n !== Inf && n !== -Inf ? n : 0; };
const hex = (h) => {
  if (charCodeAt(h, 0) !== 35 || h.length !== 7) return null;
  const at = (i) => {
    let v = 0;
    for (let k = i; k < i + 2; k++) {
      const c = charCodeAt(h, k);
      const d = c >= 97 ? c - 87 : c >= 65 ? c - 55 : c - 48;
      if (d < 0 || d > 15) return -1;
      v = v * 16 + d;
    }
    return v / 255;
  };
  const r = at(1), g = at(3), b = at(5);
  return r < 0 || g < 0 || b < 0 ? null : 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const quote = (text) => {
  let out = '"';
  const s = Str(text);
  for (let i = 0; i < s.length && i < 80; i++) {
    const c = charCodeAt(s, i);
    if (c < 32 || c === 34 || c === 92 || c > 126) {
      const d = '0123456789abcdef';
      out += '\\u' + d[(c >> 12) & 15] + d[(c >> 8) & 15] + d[(c >> 4) & 15] + d[c & 15];
    } else out += fromCharCode(c);
  }
  return out + '"';
};
const numbers = (list) => {
  let out = '[';
  for (let i = 0; i < list.length; i++) out += (i ? ',' : '') + num(list[i]);
  return out + ']';
};
const texts = (list) => {
  let out = '[';
  for (let i = 0; i < list.length; i++) out += (i ? ',' : '') + quote(list[i]);
  return out + ']';
};
export function sidegridTrial(plan) {
  const card = (id, x, y) => ({ id, x, y, w: 380, h: 220, variant: 0, state: 'normal', load: 0.5, texts: [{ x: x + 20, y: y + 20, w: 200, h: 60 }] });
  const fresh = () => [card('a', 40, 40), card('b', 460, 40), card('c', 40, 300)];
  const cards = fresh();
  let seed = 12345;
  const rand = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const lineOf = () => {
    const s = Str(new Err().stack);
    const at = indexOf(s, 'effect.js:');
    if (at < 0) return 0;
    let n = 0;
    for (let i = at + 10; i < s.length; i++) {
      const d = charCodeAt(s, i) - 48;
      if (d < 0 || d > 9) break;
      n = n * 10 + d;
    }
    return n;
  };
  const problems = [];
  const told = create(null);
  const trouble = (kind, name) => {
    if (told[kind + name] || problems.length >= MOST) return;
    told[kind + name] = true;
    problems[problems.length] = { kind, name, line: lineOf() };
  };
  const written = [];
  const writtenSeen = create(null);
  const images = [];
  const imagesSeen = create(null);
  let things = 0;
  const cell = new Arr(CELLS);
  for (let i = 0; i < CELLS; i++) cell[i] = plan.card;
  const clips = [];
  const colour = (c) => {
    if (typeof c !== 'string') return null;
    const slash = indexOf(c, '/');
    const base = slash < 0 ? c : slice(c, 0, slash);
    if (!hasOwn(plan.luma, base)) {
      if (!writtenSeen[c] && written.length < MOST) {
        writtenSeen[c] = true;
        written[written.length] = c;
      }
      const l = hex(c);
      return l == null ? null : { luma: l, share: 1 };
    }
    const share = slash < 0 ? 1 : clamp(num(slice(c, slash + 1)), 0, 100) / 100;
    return { luma: plan.luma[base], share };
  };
  // What a paint puts on the picture: a light and how much of it.
  const made = create(null);
  const paintOf = (p, alpha) => {
    if (typeof p === 'string' && (alpha == null || typeof alpha === 'number')) {
      const key = p + '|' + alpha;
      return made[key] || (made[key] = paintFor(p, alpha));
    }
    return paintFor(p, alpha);
  };
  const paintFor = (p, alpha) => {
    const a = clamp(alpha == null ? 1 : num(alpha), 0, 1);
    const items = [];
    if (typeof p === 'string') items[0] = [p, 1];
    else if (p) {
      const stops = p.stops;
      if (isArray(stops)) {
        const count = stops.length;
        for (let i = 0; i < count && i < 16; i++) {
          const stop = stops[i], at = stop[1], share = stop[2];
          items[i] = [at, share == null ? 1 : share];
        }
      }
    }
    let sum = 0, n = 0, share = 0;
    for (let i = 0; i < items.length; i++) {
      const k = colour(items[i][0]);
      if (k && k.luma != null) {
        sum += k.luma;
        share += k.share * clamp(num(items[i][1]), 0, 1);
        n++;
      }
    }
    return n ? { luma: sum / n, a: a * (share / n) } : null;
  };
  const clipped = (x0, y0, x1, y1) => {
    if (clips.length === 0) return [x0, y0, x1, y1];
    let box = [x0, y0, x1, y1];
    for (let i = 0; i < clips.length; i++) box = [max(box[0], clips[i][0]), max(box[1], clips[i][1]), min(box[2], clips[i][2]), min(box[3], clips[i][3])];
    return box;
  };
  const lay = (i, k, paint) => {
    cell[i] = cell[i] * (1 - paint.a * k) + paint.luma * paint.a * k;
  };
  const cw = SIZE.w / WIDE, ch = SIZE.h / HIGH;
  // Covers the cells under a box with the share of each the shape takes up: exactly for a rectangle, by four points otherwise.
  const cover = (x0, y0, x1, y1, inside, paint) => {
    const box = clipped(x0, y0, x1, y1);
    if (!(box[2] > box[0] && box[3] > box[1]) || !paint) return;
    const c0 = clamp(floor(box[0] / cw), 0, WIDE - 1), c1 = clamp(floor((box[2] - 1e-6) / cw), 0, WIDE - 1);
    const r0 = clamp(floor(box[1] / ch), 0, HIGH - 1), r1 = clamp(floor((box[3] - 1e-6) / ch), 0, HIGH - 1);
    for (let r = r0; r <= r1; r++) {
      for (let c = c0; c <= c1; c++) {
        const ax = max(box[0], c * cw), bx = min(box[2], (c + 1) * cw), ay = max(box[1], r * ch), by = min(box[3], (r + 1) * ch);
        if (bx <= ax || by <= ay) continue;
        let k = ((bx - ax) * (by - ay)) / (cw * ch);
        if (inside) {
          let hit = 0;
          for (let sy = 0; sy < 2; sy++) for (let sx = 0; sx < 2; sx++) if (inside(ax + ((sx + 0.5) * (bx - ax)) / 2, ay + ((sy + 0.5) * (by - ay)) / 2)) hit++;
          k = (k * hit) / 4;
        }
        lay(r * WIDE + c, k, paint);
      }
    }
  };
  // A line of some width: the share of the cells along it that it takes up.
  const stroke = (points, o, closed) => {
    const paint = paintOf(o.stroke, o.alpha);
    if (!paint || !isArray(points)) return;
    const width = clamp(num(o.width == null ? 1 : o.width), 0, 400);
    const count = floor(points.length / 2);
    for (let i = 0; i < count - (closed ? 0 : 1); i++) {
      const x0 = num(points[i * 2]), y0 = num(points[i * 2 + 1]), x1 = num(points[((i + 1) % count) * 2]), y1 = num(points[((i + 1) % count) * 2 + 1]);
      const len = hypot(x1 - x0, y1 - y0);
      if (!(len > 0)) continue;
      // A line wider than a cell takes up every cell it crosses: a square of its width at each step along it.
      const wide = width > cw / 2;
      const steps = clamp(ceil(len / (wide ? width : cw / 2)), 1, 400);
      for (let s = 0; s < steps; s++) {
        const x = x0 + ((x1 - x0) * (s + 0.5)) / steps, y = y0 + ((y1 - y0) * (s + 0.5)) / steps;
        if (wide) {
          cover(x - width / 2, y - width / 2, x + width / 2, y + width / 2, null, paint);
          continue;
        }
        const box = clipped(x, y, x + 0.001, y + 0.001);
        if (!(box[2] > box[0]) || x < 0 || y < 0 || x >= SIZE.w || y >= SIZE.h) continue;
        lay(floor(y / ch) * WIDE + floor(x / cw), clamp((width * (len / steps)) / (cw * ch), 0, 1), paint);
      }
    }
  };
  const ring = (x, y, rx, ry) => {
    const out = [];
    for (let i = 0; i < 16; i++) {
      out[out.length] = x + rx * cos((i * PI) / 8);
      out[out.length] = y + ry * sin((i * PI) / 8);
    }
    return out;
  };
  // Each field of what the effect hands over is read once, so a getter cannot answer one thing to the check and another to the next.
  const take = (o) => {
    if (o == null) return {};
    const fill = o.fill, stroke = o.stroke, alpha = o.alpha, width = o.width, close = o.close;
    return { fill, stroke, alpha, width, close };
  };
  const finish = (o) => {
    things++;
    return take(o);
  };
  const methods = {
    rect: (x, y, w, h, o0) => {
      const o = finish(o0);
      x = num(x); y = num(y); w = num(w); h = num(h);
      cover(min(x, x + w), min(y, y + h), max(x, x + w), max(y, y + h), null, o.fill ? paintOf(o.fill, o.alpha) : null);
      if (o.stroke) stroke([x, y, x + w, y, x + w, y + h, x, y + h], o, true);
    },
    circle: (x, y, r, o0) => {
      const o = finish(o0);
      x = num(x); y = num(y); r = abs(num(r));
      cover(x - r, y - r, x + r, y + r, (px, py) => (px - x) * (px - x) + (py - y) * (py - y) <= r * r, o.fill ? paintOf(o.fill, o.alpha) : null);
      if (o.stroke) stroke(ring(x, y, r, r), o, true);
    },
    ellipse: (x, y, rx, ry, o0) => {
      const o = finish(o0);
      x = num(x); y = num(y); rx = abs(num(rx)); ry = abs(num(ry));
      cover(x - rx, y - ry, x + rx, y + ry, (px, py) => ((px - x) / (rx || 1)) ** 2 + ((py - y) / (ry || 1)) ** 2 <= 1, o.fill ? paintOf(o.fill, o.alpha) : null);
      if (o.stroke) stroke(ring(x, y, rx, ry), o, true);
    },
    path: (points, o0) => {
      const o = finish(o0);
      const list = [];
      if (isArray(points)) {
        const count = points.length;
        for (let i = 0; i < count && i < 4000; i++) list[i] = num(points[i]);
      }
      let x0 = Inf, y0 = Inf, x1 = -Inf, y1 = -Inf;
      for (let i = 0; i + 1 < list.length; i += 2) {
        x0 = min(x0, list[i]); x1 = max(x1, list[i]); y0 = min(y0, list[i + 1]); y1 = max(y1, list[i + 1]);
      }
      if (o.fill && x1 > x0 && y1 > y0) {
        const n = floor(list.length / 2);
        const inside = n <= 32 ? (px, py) => {
          let odd = false;
          for (let i = 0, j = n - 1; i < n; j = i++) {
            const xi = list[i * 2], yi = list[i * 2 + 1], xj = list[j * 2], yj = list[j * 2 + 1];
            if (yi > py !== yj > py && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi) odd = !odd;
          }
          return odd;
        } : null;
        cover(x0, y0, x1, y1, inside, paintOf(o.fill, inside ? o.alpha : num(o.alpha == null ? 1 : o.alpha) * 0.5));
      }
      if (o.stroke) stroke(list, o, !!o.close);
    },
    curve: (points, o0) => methods.path(points, o0),
    // A picture is of a light the checker cannot know: it counts as a mid grey.
    image: (name, x, y, w, h, o0) => {
      const o = finish(o0);
      const s = Str(name);
      if (!imagesSeen[s] && images.length < MOST) {
        imagesSeen[s] = true;
        images[images.length] = s;
      }
      x = num(x); y = num(y); w = num(w); h = num(h);
      cover(min(x, x + w), min(y, y + h), max(x, x + w), max(y, y + h), null, { luma: 0.5, a: clamp(o.alpha != null ? num(o.alpha) : 1, 0, 1) });
    },
    inside: (c, fn) => {
      if (c && typeof fn === 'function') {
        const cx = num(c.x), cy = num(c.y), cwide = num(c.w), chigh = num(c.h);
        clips[clips.length] = [cx, cy, cx + cwide, cy + chigh];
        try {
          fn();
        } finally {
          clips.length = clips.length - 1;
        }
      }
    },
  };
  // What is not a drawing call is told, not thrown, so the rest of the effect is seen too.
  const g = new Prox(methods, {
    get: (target, key) => (typeof key !== 'string' || hasOwn(target, key) ? target[key] : () => trouble('call', 'g.' + key)),
  });
  const handlers = create(null);
  const frames = [];
  const fx = {
    get cards() {
      return fresh();
    },
    get size() {
      return { w: SIZE.w, h: SIZE.h };
    },
    level: 'full',
    rand,
    option: (id) => plan.options[id],
    on: (event, fn) => {
      const name = Str(event);
      if (!hasOwn(plan.events, name)) return trouble('event', name);
      if (!handlers[name]) handlers[name] = [];
      handlers[name][handlers[name].length] = fn;
    },
    frame: (fn) => {
      frames[frames.length] = fn;
    },
  };
  effect(fx);
  const fire = [['arrive', { card: cards[0] }], ['state', { card: cards[1], to: 'danger' }], ['change', { card: cards[2], up: true }], ['page', {}], ['alert', { to: 'danger' }], ['touch', { x: 640, y: 360 }]];
  const drawn = [];
  // As the lab judges it: a quarter of the picture changing clearly between light and dark, in turn, is a flash.
  let ref = null, dir = 0, times = [], most = 0;
  for (let i = 0; i < plan.frames; i++) {
    if (i >= 10 && i < 10 + fire.length) {
      const list = handlers[fire[i - 10][0]] || [];
      for (let k = 0; k < list.length; k++) list[k](fire[i - 10][1]);
    }
    things = 0;
    for (let k = 0; k < CELLS; k++) cell[k] = plan.card;
    for (let k = 0; k < frames.length; k++) frames[k](i * DT, DT, g);
    drawn[drawn.length] = things;
    const now = new Arr(CELLS);
    for (let k = 0; k < CELLS; k++) now[k] = cell[k];
    if (!ref) ref = now;
    let up = 0, down = 0;
    for (let k = 0; k < CELLS; k++) {
      if (now[k] - ref[k] > 0.1) up++;
      if (ref[k] - now[k] > 0.1) down++;
    }
    const way = up > CELLS / 4 ? 1 : down > CELLS / 4 ? -1 : 0;
    if (way) {
      ref = now;
      if (way !== dir) {
        dir = way;
        times[times.length] = i * DT;
      }
    }
    const kept = [];
    for (let k = 0; k < times.length; k++) if (i * DT - times[k] < 1000) kept[kept.length] = times[k];
    times = kept;
    most = max(most, times.length);
  }
  let found = '[';
  for (let i = 0; i < problems.length; i++) found += (i ? ',' : '') + '{"kind":' + quote(problems[i].kind) + ',"name":' + quote(problems[i].name) + ',"line":' + num(problems[i].line) + '}';
  return '{"drawn":' + numbers(drawn) + ',"flips":' + num(most) + ',"problems":' + found + '],"written":' + texts(written) + ',"images":' + texts(images) + '}';
}
