// Stand-ins for what a camera sees: a few simple places of our own, in the 16:9 of a camera.

type Draw = (context: OffscreenCanvasRenderingContext2D) => void;

const [WIDTH, HEIGHT] = [640, 360];

function box(context: OffscreenCanvasRenderingContext2D, color: string, x: number, y: number, w: number, h: number) {
  context.fillStyle = color;
  context.fillRect(x, y, w, h);
}

function round(context: OffscreenCanvasRenderingContext2D, color: string, x: number, y: number, radius: number) {
  context.fillStyle = color;
  context.beginPath();
  context.arc(x, y, radius, 0, 7);
  context.fill();
}

const door: Draw = (context) => {
  box(context, "#8d8478", 0, 0, WIDTH, HEIGHT);
  box(context, "#5f5a55", 0, 290, WIDTH, 70);
  box(context, "#d8d2c6", 244, 50, 152, 244);
  box(context, "#2f5468", 254, 60, 132, 234);
  box(context, "#9fc4d4", 280, 84, 80, 46);
  round(context, "#e6c36a", 368, 186, 7);
  box(context, "#4a3b30", 232, 304, 176, 20);
  box(context, "#e9dca8", 424, 112, 18, 30);
  box(context, "#6b4a36", 150, 252, 46, 44);
  round(context, "#4d7a46", 173, 236, 34);
};

const driveway: Draw = (context) => {
  box(context, "#9db8c9", 0, 0, WIDTH, 130);
  box(context, "#54714a", 0, 130, WIDTH, 230);
  context.fillStyle = "#77777a";
  context.beginPath();
  context.moveTo(230, 130);
  context.lineTo(400, 130);
  context.lineTo(590, HEIGHT);
  context.lineTo(60, HEIGHT);
  context.fill();
  box(context, "#a8423a", 236, 214, 176, 52);
  box(context, "#a8423a", 268, 178, 108, 40);
  box(context, "#b9d3df", 278, 186, 40, 28);
  box(context, "#b9d3df", 326, 186, 40, 28);
  round(context, "#1d1d20", 272, 268, 22);
  round(context, "#1d1d20", 378, 268, 22);
};

const garden: Draw = (context) => {
  box(context, "#a9c6d6", 0, 0, WIDTH, 120);
  box(context, "#5d8748", 0, 150, WIDTH, 210);
  for (let x = 0; x < WIDTH; x += 40) box(context, "#8a6a48", x + 4, 100, 30, 70);
  box(context, "#6e5238", 0, 122, WIDTH, 10);
  box(context, "#6b4a36", 496, 140, 22, 90);
  round(context, "#3e6b39", 508, 120, 62);
  box(context, "#6b4a36", 90, 268, 210, 44);
  for (let i = 0; i < 9; i++) round(context, ["#e2685a", "#f0c24f", "#d98bc0"][i % 3], 108 + i * 22, 262, 10);
};

const garage: Draw = (context) => {
  box(context, "#a79d8f", 0, 0, WIDTH, HEIGHT);
  box(context, "#6a6764", 0, 296, WIDTH, 64);
  box(context, "#55504b", 0, 0, WIDTH, 40);
  box(context, "#e5e1d8", 140, 92, 360, 208);
  for (let y = 128; y < 300; y += 36) box(context, "#b9b4aa", 140, y, 360, 4);
  for (let x = 176; x < 480; x += 82) box(context, "#7d97a8", x, 100, 52, 20);
  box(context, "#3f4a52", 548, 236, 46, 64);
};

const SCENES = [door, garage, garden, driveway];
/** A camera that is called after a place gets that one. */
const CALLED: [RegExp, Draw][] = [
  [/door/i, door],
  [/drive/i, driveway],
  [/garage/i, garage],
  [/garden|yard/i, garden],
];

/** A picture of a camera has a name that says so. */
export const isCamera = (name: string) => /camera|snap|still|latest\.jpg|doorbell/i.test(name);

/** The same name gets the same place, also with other words after a `?`, under which a camera is asked for again. */
export function scene(context: OffscreenCanvasRenderingContext2D, name: string) {
  const own = name.split("?")[0];
  const sum = [...own].reduce((all, letter) => (all * 31 + letter.charCodeAt(0)) >>> 0, 7);
  (CALLED.find(([word]) => word.test(own))?.[1] ?? SCENES[sum % SCENES.length])(context);
}

export const CAMERA: [width: number, height: number] = [WIDTH, HEIGHT];
