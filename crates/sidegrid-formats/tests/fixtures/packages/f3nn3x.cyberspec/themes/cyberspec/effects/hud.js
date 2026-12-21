// Cyberspec's head-up display, after the kit by Agnel Nieves (MIT): cards scanned in with brackets, traces that stream along the foot of
// every other card, sparks and a breathing outline when a state changes, a chevron when a value moves, and a slow bar down the page.
const ease = p => 1 - (1 - p) ** 3;
export default fx => {
  const at = new Map(), bursts = [], moves = [];
  let t = 0;
  fx.on("arrive", ({ card }) => at.set(card.id, t));
  fx.on("page", () => at.clear());
  fx.on("state", ({ card, to }) => { if (to !== "normal") bursts.push({ card, to, t, seed: Array.from({ length: 28 }, () => [fx.rand(), fx.rand()]) }); });
  fx.on("change", ({ card, up }) => moves.push({ card, up, t }));
  fx.frame((now, dt, g) => {
    t = now; const calm = fx.level === "calm", { w, h } = fx.size;
    const edge = (t / (calm ? 18000 : 9000) % 1) * (h + 64);
    g.rect(0, edge - 64, w, 64, { fill: { from: [0, edge - 64], to: [0, edge], stops: [[0, "accent", 0], [1, "accent", .07]] } });
    g.rect(0, edge - 1, w, 1, { fill: "accent", alpha: .18 });
    for (const c of fx.cards) {
      if (!calm) for (const b of c.texts) if (edge >= b.y && edge - 12 <= b.y + b.h) g.rect(b.x - 2, b.y, b.w + 4, b.h, { fill: "accent", alpha: .1 });
      const age = t - (at.get(c.id) ?? -1e9);
      if (age < 560) g.inside(c, () => { const y = c.y + ease(age / 560) * c.h, k = Math.min(48, c.h * .3); g.rect(c.x, y - k, c.w, k, { fill: { from: [0, y - k], to: [0, y], stops: [[0, "accent", 0], [1, "accent", .24]] } }); g.rect(c.x, y - 1, c.w, 1, { fill: "lit" }); });
      if (age < 1820) { const L = 12 * ease(Math.min(1, age / 420)), a = age < 1320 ? .85 : .85 * (1 - (age - 1320) / 500), l = c.x - 3, r = c.x + c.w + 3, o = c.y - 3, b = c.y + c.h + 3; for (const [x, y, dx, dy] of [[l, o, 1, 1], [r, o, -1, 1], [l, b, 1, -1], [r, b, -1, -1]]) g.path([x, y + dy * L, x, y, x + dx * L, y], { stroke: "accent", alpha: a }); }
      if (c.state === "warning" || c.state === "danger") { const P = (c.state === "danger" ? 1400 : 2400) * (calm ? 2 : 1); g.rect(c.x + 1, c.y + 1, c.w - 2, c.h - 2, { stroke: c.state, width: 1.5, alpha: .15 + .4 * (.5 - .5 * Math.cos(2 * Math.PI * t / P)) }); }
      if (!calm && c.id % 2 === 0 && c.h >= 120) { const y = c.y + c.h - 6, x = c.x + 20; g.path([x, y - 10, x + 12, y - 10, x + 20, y, c.x + Math.min(c.w - 8, 172), y], { stroke: "lit", alpha: .4, dash: [10, 22], phase: -t / 28 }); }
    }
    if (calm) return;
    for (let i = bursts.length; i--;) { const b = bursts[i], p = (t - b.t) / 700; if (p >= 1) { bursts.splice(i, 1); continue; } for (const [u, v] of b.seed) g.rect(b.card.x + u * b.card.w, b.card.y - ease(p) * (8 + v * 26) + p * p * 18, 3, 3, { fill: b.to, alpha: .9 * (1 - p) }); }
    for (let i = moves.length; i--;) { const m = moves[i], p = (t - m.t) / 600, d = m.up ? -3 : 3; if (p >= 1) { moves.splice(i, 1); continue; } const x = m.card.x + m.card.w - 48, y = m.card.y + 14 + (m.up ? -4 : 4) * ease(p); g.path([x - 4, y - d, x, y + d, x + 4, y - d], { stroke: m.up ? "lit" : "warning", width: 1.5, alpha: 1 - p }); }
  });
};
