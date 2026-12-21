// Petals (or sparks, in the hangar) drifting behind the cards: the opening shot of a title card.
export default fx => {
  const spark = fx.option("flutter") === "spark";
  if (fx.option("flutter") === "none") return;
  const bits = Array.from({ length: 16 }, () => ({ x: fx.rand(), y: fx.rand(), s: .6 + fx.rand() * .8, v: .04 + fx.rand() * .05, p: fx.rand() * 6.3, r: fx.rand() * 360 }));
  fx.frame((t, dt, g) => {
    const { w, h } = fx.size;
    for (const b of bits) {
      b.y += (spark ? -b.v : b.v) * dt / 1000;
      if (b.y > 1.05) b.y = -.05; else if (b.y < -.05) b.y = 1.05;
      const x = b.x * w + Math.sin(t / 1800 + b.p) * 24, y = b.y * h;
      if (spark) g.rect(x, y, 4 * b.s, 4 * b.s, { fill: "accent", alpha: .25 + .35 * Math.abs(Math.sin(t / 700 + b.p)), turn: 45 });
      else g.ellipse(x, y, 9 * b.s, 5 * b.s, { fill: "accent", alpha: .3, turn: b.r + t / 40 * b.s });
    }
  });
};
