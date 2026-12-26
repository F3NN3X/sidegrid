// Rain, snow and hail. Where each drop is follows from how long it fell, so nothing is kept of it, and a frame makes nothing new.

/** Numbers from 0 to 1 that are the same each time. */
export function seeded(seed: number): () => number {
  let at = seed;
  return () => {
    at = (at * 48_271) % 2_147_483_647;
    return at / 2_147_483_647;
  };
}

export interface Fall {
  width: number;
  height: number;
  /** Speeds and sizes are those of a large card, and this much of them on a smaller one. */
  scale: number;
  /** Seconds since it began, at the speed it has. */
  time: number;
  /** m/s to the right. */
  wind: number;
  count: number;
  color: string;
  /** How solid the nearest of them are at most. */
  solid: number;
}

const MOST = 500;
/** For each of the most there can be: where it is across, how far it was at the start, and how fast and large it is. */
const [ACROSS, START, OWN] = [new Float32Array(MOST), new Float32Array(MOST), new Float32Array(MOST)];
const random = seeded(7);
for (let i = 0; i < MOST; i++) [ACROSS[i], START[i], OWN[i]] = [random(), random(), random()];

/** Three lots, each drawn at once. The far ones are thin and faint. */
const LOTS = [0, 1, 2];
/** Each time a drop falls it is somewhere else. */
const ELSEWHERE = 0.618;
/** So many px a second the wind takes a drop along, for each m/s of it. */
const [RAIN_DRIFT, SNOW_DRIFT, HAIL_DRIFT] = [34, 9, 14];

const [PALE, WIDE] = [
  [0.45, 0.7, 1],
  [1, 1.3, 1.7],
];
export function rain(
  context: CanvasRenderingContext2D,
  { width, height, scale, time, wind, count, color, solid }: Fall,
) {
  context.strokeStyle = color;
  const aside = wind * RAIN_DRIFT * scale;
  for (const lot of LOTS) {
    context.globalAlpha = PALE[lot] * solid;
    context.lineWidth = WIDE[lot];
    context.beginPath();
    for (let i = lot; i < Math.min(count, MOST); i += 3) {
      const speed = (520 + 200 * lot + 160 * OWN[i]) * scale;
      const long = speed * 0.046;
      const whole = height + long;
      const fell = START[i] * whole + speed * time;
      const times = Math.floor(fell / whole);
      const y = fell - times * whole;
      const reach = (Math.abs(aside) * whole) / speed;
      const from = ((ACROSS[i] + times * ELSEWHERE) % 1) * (width + reach) - (aside > 0 ? reach : 0);
      const x = from + (aside * y) / speed;
      context.moveTo(x, y);
      context.lineTo(x - (aside * long) / speed, y - long);
    }
    context.stroke();
  }
}

const FAINT = [0.85, 0.95, 1];
export function snow(
  context: CanvasRenderingContext2D,
  { width, height, scale, time, wind, count, color, solid }: Fall,
) {
  context.fillStyle = color;
  const aside = wind * SNOW_DRIFT * scale;
  for (const lot of LOTS) {
    context.globalAlpha = FAINT[lot] * solid;
    context.beginPath();
    for (let i = lot; i < Math.min(count, MOST); i += 3) {
      const size = (1.2 + 0.4 * lot + 0.4 * OWN[i]) * Math.max(scale, 0.7);
      const speed = (35 + 25 * lot + 30 * OWN[i]) * scale;
      const whole = height + size * 2;
      const fell = START[i] * whole + speed * time;
      const times = Math.floor(fell / whole);
      const y = fell - times * whole - size;
      const room = width + 40;
      const sways = Math.sin(time * (0.6 + OWN[i]) + i) * 10 * scale;
      const x = (((ACROSS[i] + times * ELSEWHERE) * room + aside * time + sways) % room) - 20;
      const at = x < -20 ? x + room : x;
      context.moveTo(at + size, y);
      context.arc(at, y, size, 0, Math.PI * 2);
    }
    context.fill();
  }
}

/** Of its way this much is the jump it makes from the foot of the card, and so high it is. */
const [JUMP, HIGH] = [0.22, 0.09];
export function hail(
  context: CanvasRenderingContext2D,
  { width, height, scale, time, wind, count, color, solid }: Fall,
) {
  context.fillStyle = color;
  context.globalAlpha = solid;
  context.beginPath();
  for (let i = 0; i < Math.min(count, MOST); i++) {
    const size = (1.8 + OWN[i]) * Math.max(scale, 0.7);
    const speed = (800 + 250 * OWN[i]) * scale;
    const way = height * (1 + JUMP);
    const fell = START[i] * way + speed * time;
    const times = Math.floor(fell / way);
    const at = fell - times * way;
    const jumped = Math.max(at / height - 1, 0) / JUMP;
    const y = jumped > 0 ? height * (1 - 4 * HIGH * jumped * (1 - jumped)) : at;
    const x = ((ACROSS[i] + times * ELSEWHERE) % 1) * width + ((wind * HAIL_DRIFT * at) / speed) * scale;
    const aside = jumped * (OWN[i] - 0.5) * 60 * scale;
    context.moveTo(x + aside + size, y - size);
    context.arc(x + aside, y - size, size, 0, Math.PI * 2);
  }
  context.fill();
}
