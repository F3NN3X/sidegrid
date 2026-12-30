import { expect, it, vi } from "vitest";
import pc from "../../../builtin/sources/pc/source.json";
import cases from "../../../tests/cases/names.json";
import parts from "../../../tests/cases/parts.json";
import type { Widget, WireHistory, WireShownConnection } from "../../formats/types";
import { Known } from "./known";
import { Names, safe } from "./names";
import type { Info } from "./reading";
import { named } from "./rows";
import { shownOn } from "./several";
import { Stats } from "./stats";
import { withSums } from "./sums";

it("asks the server only for what the screen may have, and never for what is no name", () => {
  const infos = new Map<string, Info>([
    ["cpu.name", { type: "text" }],
    ["drives", { type: "list", key: "name", fields: { temp: { unit: "°C" } } }],
  ]);
  const known = new Known(infos, ["cpu.load", "cpu.name", "drives", "sensors.*.*"]);
  const settings = [{ type: "value", id: "value", title: "Value", default: "" }];
  const names = Names.of({ id: "a", widget: "mine/a" }, { settings } as unknown as Widget, known, new Map());
  const held: Record<string, unknown> = { "cpu.load": 5, "cpu.name": "Example 9", drives: [{ name: "C", temp: 40 }] };
  const asked = new Set<string>();
  const look = {
    live: (name: string) => asked.add(name) && held[name],
    own: () => {},
    state: () => undefined,
    isOld: (name: string) => asked.add(name) && false,
    now: () => 0,
  };
  const read = (raw: string) => {
    const name = names.whole(raw)(look);
    names.isOld(name, look);
    return names.get(name, look);
  };
  expect(["cpu.load", "drives.c.temp"].map(read)).toEqual([5, 40]);
  for (const raw of ["{set.value}", "{cpu.name}", "cpu.load@max", "gpu.load", "sensors.a.{cpu.none}", "*"])
    expect(read(raw), raw).toBeUndefined();
  // A chosen value's name stays whole in front of @max.
  const chosen = Names.of(
    { id: "a", widget: "mine/a", settings: { value: "cpu.load" } } as never,
    { settings } as unknown as Widget,
    known,
    new Map(),
  );
  expect(chosen.whole("{set.value}@max")(look)).toBe("cpu.load@max");
  read("sensors.a.b");
  expect([...asked].sort()).toEqual(["cpu.load", "cpu.name", "drives", "sensors.a.b"]);
});

it("has a name stand for a microphone only when the file itself says so", () => {
  const known = new Known(new Map(), ["audio.*.*", "audio.microphone.*"]);
  const mic = "audio.microphone.input-a";
  const settings = ["microphone", "input-a", mic].map((value, i) => ({ type: "text", id: `s${i}`, default: value }));
  const widget = { settings, source: "audio" } as unknown as Widget;
  const names = Names.of({ id: "a", widget: "mine/a" }, widget, known, new Map([["of", mic]]));
  const look = { live: () => undefined, own: () => {}, state: () => undefined, isOld: () => false, now: () => 0 };
  for (const raw of [mic, "audio.microphone.{set.s1}"]) expect(names.whole(raw)(look), raw).toBe(mic);
  for (const raw of ["audio.{set.s0}.{set.s1}", "{set.s2}", "{my.of}", "this.microphone.input-a"])
    expect(names.whole(raw)(look), raw).toBe("");
});

it("gives a row what the Studio left out of it", () => {
  const fields = [
    { type: "text", id: "title", default: "" },
    { type: "switch", id: "loud", default: true },
    { type: "number", id: "least", of: "value" },
  ];
  const widget = { settings: [{ type: "list", id: "rows", fields, default: [] }] } as unknown as Widget;
  const card = { id: "a", widget: "mine/a", settings: { rows: [{ title: "Boats" }, { loud: false }] } };
  const names = Names.of(card, widget, new Known(new Map(), []), new Map());
  expect(names.settings().rows).toEqual([
    { title: "Boats", loud: true },
    { title: "", loud: false },
  ]);
});

it("has the user's calls stand for nothing in the widget of a package", () => {
  const known = new Known(new Map(), ["discord.channel"]);
  const widget = { settings: [{ type: "value", id: "v", default: "discord.channel" }] } as unknown as Widget;
  const look = { live: () => undefined, own: () => {}, state: () => undefined, isOld: () => false, now: () => 0 };
  for (const [of, is] of Object.entries({ mine: "discord.channel", sidegrid: "discord.channel", "acme.lights": "" })) {
    const names = Names.of({ id: "a", widget: `${of}/a` }, widget, known, new Map());
    for (const raw of ["discord.channel", "{set.v}"]) expect(names.whole(raw)(look), of).toBe(is);
  }
});

it("has them stand for nothing in what the screen of a package says to a widget of Sidegrid", () => {
  const known = new Known(new Map(), ["discord.channel"]);
  const settings = [{ type: "value", id: "v", default: "discord.channel" }];
  const widget = { settings, view: { text: "{discord.channel}" } } as unknown as Widget;
  const look = { live: () => undefined, own: () => {}, state: () => undefined, isOld: () => false, now: () => 0 };
  const card = { id: "a", widget: "sidegrid/a" };
  for (const isForeign of [true, false]) {
    const names = Names.of(card, widget, known, new Map(), { sent: { isForeign } });
    const is = (names: Names) => ["discord.channel", "{set.v}"].map((raw) => names.whole(raw)(look));
    const all = "discord.channel";
    expect(is(names)).toEqual(isForeign ? [all, ""] : [all, all]);
    expect(is(names.ofScreen())).toEqual(isForeign ? ["", ""] : [all, all]);
  }
});

it("has what Spotify plays only for a widget that is made for it", () => {
  const known = new Known(new Map(), ["spotify.title"]);
  const look = { live: () => undefined, own: () => {}, state: () => undefined, isOld: () => false, now: () => 0 };
  const settings = [{ type: "value", id: "v", default: "spotify.title" }];
  const widget = { source: "spotify", settings, view: { text: "{this.title}" } } as unknown as Widget;
  const is = (of: string, raw: string, isForeign = false) =>
    Names.of({ id: "a", widget: `${of}/a` }, widget, known, new Map(), { sent: { isForeign } }).whole(raw)(look);
  expect([is("sidegrid", "this.title"), is("sidegrid", "this.title", true)]).toEqual([
    "spotify.title",
    "spotify.title",
  ]);
  for (const raw of ["spotify.title", "{set.v}"]) expect(is("sidegrid", raw), raw).toBe("");
  expect([is("acme.lights", "this.title"), is("sidegrid", "this.album", true)]).toEqual(["", ""]);
});

it("calls a value of one in a list by its row's name and the field", () => {
  const disks = { type: "list", key: "id", fields: { id: {}, name: {}, temp: {}, rms: { label: "Average" } } } as Info;
  const cores = { type: "list", key: "id", fields: { id: {}, load: {} } } as Info;
  const infos = new Map([
    ["cpu.load", { label: "Processor load" }],
    ["pkg.acme.nas.home.disks", disks],
    ["cores", cores],
  ]);
  const names = Names.of({ id: "a", widget: "mine/a" }, {} as Widget, new Known(infos, [...infos.keys()]), new Map());
  const asked: string[] = [];
  const called = (name: string, rows?: unknown) =>
    names.called(name, {
      live: (list) => {
        asked.push(list);
        return rows;
      },
    });
  // Without a list nothing is read for it.
  expect(called("cpu.load")).toEqual({ label: "Processor load", isThere: true });
  expect(called("cores.0.load")).toEqual({ label: undefined, isThere: true });
  expect(called("nobody.knows.this").label).toBeUndefined();
  expect(asked).toEqual([]);

  const disk = "pkg.acme.nas.home.disks.sda-1";
  const rows = [{ id: "sda.1", name: "Disk C" }, { id: "sdb" }];
  expect(called(`${disk}.temp`, rows)).toEqual({ label: "Disk C, temperature", isThere: true });
  expect(called(`${disk}.rms@max`, rows)).toEqual({ label: "Disk C, Average", isThere: true });
  // It has no name, it isn't there, or nobody has said yet.
  const guessed = (row: string) => ({ label: `${row}, temperature`, isThere: false });
  expect(called("pkg.acme.nas.home.disks.sdb.temp", rows)).toEqual(guessed("sdb"));
  expect(called(`${disk}.temp`, [])).toEqual(guessed("sda 1"));
  expect(called(`${disk}.temp`)).toEqual(guessed("sda 1"));
  expect(new Set(asked)).toEqual(new Set(["pkg.acme.nas.home.disks"]));
});

it("writes a word as a part of a name as the server does", () => {
  for (const { word, part } of parts.cases) expect(safe(word), word).toBe(part);
});

it("finds rows by a setting, against the cases both languages share", () => {
  const { settings, values, cases: all, uses } = cases;
  const infos = new Map(Object.entries(pc.values as Record<string, Info>));
  for (const { about, name, chosen, is, uses: more = [] } of all) {
    // The server gives no more than this.
    const known = new Known(infos, [...uses, ...more]);
    const card = { id: "a", widget: "mine/a", settings: chosen };
    const names = Names.of(card, { settings } as unknown as Widget, known, new Map());
    const look = {
      live: (one: string) => (values as Record<string, unknown>)[one],
      own: () => {},
      isOld: () => false,
      state: () => undefined,
      now: () => 0,
    };
    expect(names.get(names.whole(name)(look), look), about).toEqual(is);
  }
});

it("reads the past of a row by the name the server keeps it by, also when Auto goes to another row", async () => {
  const [settings, id] = [[{ type: "choice", id: "device", from: "gpus", auto: "gpu.id", default: "auto" }], "gpus"];
  const known = new Known(new Map(Object.entries(pc.values as Record<string, Info>)), ["gpus", "gpu.id"]);
  const asked: string[] = [];
  const stats = new Stats(
    async (name) => {
      asked.push(name);
      return undefined;
    },
    () => {},
  );
  const names = Names.of({ id: "a", widget: "mine/a" }, { settings } as unknown as Widget, known, new Map(), { stats });
  const rows = [
    { id: "One (1)", load: 5 },
    { id: "two", load: 7 },
  ];
  let auto = "One (1)";
  const look = {
    live: (name: string) => (name === "gpus" ? rows : auto),
    own: () => {},
    isOld: () => false,
    state: () => undefined,
    now: () => 0,
  };
  const past = (raw: string) => names.kept(names.whole(raw)(look));
  expect(past("gpus.{set.device}.load")).toBe("gpus.one-1.load");
  names.get(names.whole("gpus.{set.device}.load@max")(look), look);
  await Promise.resolve();
  expect(names.get(names.whole("gpus.{set.device}.load@max")(look), look)).toBe(5);
  auto = "two";
  expect(past("gpus.{set.device}.load")).toBe("gpus.two.load");
  names.get(names.whole("gpus.{set.device}.load@max")(look), look);
  expect(asked).toEqual(["gpus.one-1.load", "gpus.two.load"]);
  const row = names.in({
    frame: names.frame(id),
    own: "row",
    key: "two",
    now: () => ({ item: rows[1], n: 2, past: "two" }),
  });
  expect(row.kept("item.load")).toBe("gpus.two.load");
  // One that is gone is said to be gone, so its graph has a gap.
  expect([names.isSaid("gpus.three.load", look), names.kept("gpus..load")]).toEqual([true, undefined]);
});

it("gives a row of several connections, and the first of those written alike, the past the server has", () => {
  const [fields, live] = [{ load: { history: true } }, new Map<string, unknown>()];
  const infos = new Map<string, Info>();
  for (const id of ["home", "away"]) {
    infos.set(`pkg.a.b.${id}.disks`, { type: "list", key: "slot", fields } as unknown as Info);
    live.set(`pkg.a.b.${id}.disks`, [{ slot: "Disk (1)" }, { slot: "disk 1" }, {}]);
  }
  const several = ["home", "away"].map((id) => ({ id, name: id, source: `pkg.a.b.${id}` }));
  const card = { id: "a", widget: "a.b/w", connections: "all" } as const;
  const names = Names.of(card, {} as Widget, new Known(infos, [...infos.keys()]), new Map(), { several });
  const look = {
    live: (name: string) => live.get(name),
    own: () => {},
    isOld: () => false,
    state: () => "ok",
    now: () => 0,
  };
  const list = names.whole("this.disks")(look);
  const rows = named(names.get(list, look) as unknown[], names.keyOf(list));
  const past = rows.map((one) =>
    names.in({ frame: names.frame(list), own: "", key: one.key, now: () => one }).kept("item.load"),
  );
  const [home, away] = ["home", "away"].map((id) => `pkg.a.b.${id}.disks.disk-1.load`);
  expect(past.filter((one) => one !== undefined)).toEqual([home, away]);
});

it("has the past of a sum over several connections, a gap only where none of them is known, and none without a way", async () => {
  const infos = new Map<string, Info>();
  for (const id of ["home", "away"]) {
    infos.set(`pkg.a.b.${id}.speed`, { together: "sum" } as Info);
    infos.set(`pkg.a.b.${id}.mood`, {} as Info);
  }
  const several = ["home", "away"].map((id) => ({ id, name: id, source: `pkg.a.b.${id}` }));
  const card = { id: "a", widget: "a.b/w", connections: "all" } as const;
  const names = Names.of(card, {} as Widget, new Known(infos, [...infos.keys()]), new Map(), { several });
  expect(names.kept("this.mood")).toBeUndefined();
  const kept: Record<string, WireHistory["points"]> = {
    "pkg.a.b.home.speed": [
      [0, 1, 2, 3],
      [1000, 4, 5, 6],
      [2000, null, null, null],
    ],
    "pkg.a.b.away.speed": [
      [1000, 10, 20, 30],
      [3000, null, null, null],
    ],
  };
  const ask = withSums(async (name, _, above) => ({
    name,
    ...(above !== undefined && { above: above + 1 }),
    from: 0,
    to: 4000,
    step: 1000,
    points: kept[name],
    min: 0,
    mean: 0,
    max: 0,
  }));
  const past = await ask(names.kept("this.speed") as string, 5);
  expect(past).toMatchObject({
    points: [
      [0, 1, 2, 3],
      [1000, 14, 25, 36],
      [2000, 10, 20, 30],
      [3000, null, null, null],
    ],
    ...{ min: 1, max: 36 },
  });
  // How long above: one connection as the server says it, and of a sum the sum, 25 and then 20 for a second each.
  expect((await ask("pkg.a.b.home.speed", 5, 80))?.above).toBe(81);
  const sum = names.kept("this.speed") as string;
  expect((await Promise.all([19, 20, 25].map((limit) => ask(sum, 5, limit)))).map((one) => one?.above)).toEqual([
    2, 1, 0,
  ]);
});

it("shows the connections of what a copied widget reads, and not of the folder it is in", () => {
  const all = [{ id: "home", name: "Home", of: "pkg.a.b" }] as WireShownConnection[];
  const card = { id: "a", widget: "mine/w", connections: "all" } as const;
  expect(shownOn(card, all, "pkg.a.b")?.map((one) => one.source)).toEqual(["pkg.a.b.home"]);
});

it("says whether a choice is on Auto, also because the chosen row is gone", () => {
  const settings = [{ type: "choice", id: "device", from: "gpus", auto: "gpu.id", default: "auto" }];
  const known = new Known(new Map(Object.entries(pc.values as Record<string, Info>)), ["gpus", "gpu.id"]);
  const look = {
    live: (name: string) => (name === "gpus" ? [{ id: "one" }, { id: "two" }] : "one"),
    own: () => {},
    isOld: () => false,
    state: () => undefined,
    now: () => 0,
  };
  const isAuto = (device?: string, stays?: boolean) => {
    const card = { id: "a", widget: "mine/a", settings: device ? { device } : {} };
    const own = settings.map((one) => ({ ...one, stays }));
    return Names.of(card, { settings: own } as unknown as Widget, known, new Map()).get("set.device.auto", look);
  };
  expect([undefined, "auto", "one", "two", "gone"].map((device) => isAuto(device))).toEqual([
    true,
    true,
    false,
    false,
    true,
  ]);
  expect(["auto", "one", "gone"].map((device) => isAuto(device, true))).toEqual([true, false, false]);
});

it("reads a moment again when the time zone is another one", () => {
  const settings = [{ type: "time", id: "at", title: "At", default: "2027-01-01T00:00" }];
  const known = new Known(new Map(), []);
  const names = Names.of({ id: "a", widget: "mine/a" }, { settings } as unknown as Widget, known, new Map());
  const parse = vi.spyOn(Date, "parse");
  try {
    for (const at of [1000, 2000]) {
      parse.mockReturnValue(at);
      expect(names.settings().at).toBe(at);
    }
  } finally {
    parse.mockRestore();
  }
});
