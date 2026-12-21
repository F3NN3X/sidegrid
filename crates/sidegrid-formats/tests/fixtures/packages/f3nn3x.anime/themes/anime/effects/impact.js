// Short moments on top: a shine across a card that arrives, comic impact lines where a card turns to danger, a burst where you touch.
const ease = p => 1 - (1 - p) ** 3;
export default fx => {
  const shines = [], hits = [], taps = [];
  let t = 0;
  fx.on("arrive", ({ card }) => shines.push({ card, t }));
  fx.on("state", ({ card, to }) => { if (to === "danger") hits.push({ card, t }); });
  fx.on("touch", ({ x, y }) => taps.push({ x, y, t }));
  fx.frame((now, dt, g) => {
    t = now;
    for (let i = shines.length; i--;) {
      const s = shines[i], p = (t - s.t) / 520, c = s.card;
      if (p >= 1) { shines.splice(i, 1); continue; }
      const x = c.x - 60 + ease(p) * (c.w + 120);
      g.inside(c, () => g.path([x, c.y, x + 36, c.y, x + 6, c.y + c.h, x - 30, c.y + c.h], { fill: "card", alpha: .3 * (1 - p), close: true }));
    }
    for (let i = hits.length; i--;) {
      const m = hits[i], p = (t - m.t) / 700, c = m.card;
      if (p >= 1) { hits.splice(i, 1); continue; }
      const cx = c.x + c.w / 2, cy = c.y + c.h / 2, R = Math.hypot(c.w, c.h) / 2;
      for (let k = 0; k < 18; k++) {
        const a = k * Math.PI / 9 + (k % 2) * .06, r0 = R * (.55 + .5 * ease(p)), r1 = r0 + R * .22;
        g.path([cx + Math.cos(a) * r0, cy + Math.sin(a) * r0, cx + Math.cos(a) * r1, cy + Math.sin(a) * r1], { stroke: "danger", width: 3, alpha: 1 - p, round: true });
      }
    }
    for (let i = taps.length; i--;) {
      const m = taps[i], p = (t - m.t) / 500;
      if (p >= 1) { taps.splice(i, 1); continue; }
      for (let k = 0; k < 8; k++) { const a = k * Math.PI / 4, r0 = 8 + 26 * ease(p), r1 = r0 + 12 * (1 - p); g.path([m.x + Math.cos(a) * r0, m.y + Math.sin(a) * r0, m.x + Math.cos(a) * r1, m.y + Math.sin(a) * r1], { stroke: "accent", width: 3, alpha: 1 - p, round: true }); }
    }
  });
};
