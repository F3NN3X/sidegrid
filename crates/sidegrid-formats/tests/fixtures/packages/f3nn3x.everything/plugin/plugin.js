// What the box and the cloud say, as typed values. The app signs in and asks; this only turns the answers into values.
const percent = (part, whole) => (whole ? (part / whole) * 100 : null);

export async function status({ overview, extra }, { ask, fields, notes, earlier }) {
  const nodes = [];
  for (const node of overview.nodes) {
    const detail = await ask("node", { node: node.name });
    nodes.push({
      name: node.name,
      state: detail ? "ok" : "danger",
      cpu: detail ? detail.cpu * 100 : null,
      since: detail ? detail.since : null,
    });
  }
  notes.polls = (notes.polls ?? 0) + 1;
  earlier("cpu", overview.history.map((reading) => [reading.at, reading.cpu * 100]));
  return {
    name: overview.name,
    place: fields.folder,
    cpu: overview.cpu * 100,
    "mem.used": overview.used,
    "mem.total": overview.total,
    load: overview.load,
    free: 100 - percent(overview.used, overview.total),
    health: overview.health,
    online: overview.nodes.some((node) => node.up),
    since: overview.since,
    spark: overview.history.map((reading) => reading.cpu * 100),
    shot: "snapshot/latest.jpg",
    clip: "snapshot/clip.mp4",
    tint: "#3366cc",
    level: overview.level,
    ref: overview.ref,
    diary: extra,
    nodes,
  };
}

export function slow({ disks }, { last }) {
  const found = {
    disks: disks.items.map((disk) => ({ id: disk.serial, name: disk.name, temp: disk.temp })),
  };
  for (const disk of disks.items) found[`temp.${disk.name}`] = disk.temp;
  return last.status ? found : { ...found };
}

export function account({ me }) {
  return { "account.name": me.name };
}

export function vault({ items, top, found }) {
  return {
    items: items.map(({ id, title }) => ({ id, title, cover: `api/items/${encodeURIComponent(id)}/cover?size=300` })),
    top: top.rows[0],
    found: found ? found.count : null,
  };
}

// Only of the items that a page has open now.
export async function parts(_, { ask, watched }) {
  const shown = {};
  for (const item of watched["parts.*"]) shown[`parts.${item}`] = await ask("parts", { item });
  return shown;
}

export function archive({ size, used, free }) {
  return { "archive.size": size.data.all, "archive.used": used.bytes, "archive.free": free.bytes };
}
