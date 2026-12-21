// Drops that fall from a card that turns to danger.
export default fx => {
  const drops = [];
  fx.on("state", ({ card, to }) => {
    if (to === "danger") drops.push({ x: card.x + fx.rand() * card.w, y: card.y, t: 0 });
  });
  fx.frame((t, dt, g) => {
    for (const d of drops) {
      d.t += dt;
      g.circle(d.x, d.y + d.t * 0.1, 4, { fill: "danger", alpha: Math.max(0, 1 - d.t / 1500) });
    }
    while (drops.length && drops[0].t > 1500) drops.shift();
  });
};
