import { expect, it } from "vitest";
import type { WireConnection, WireConnectionKind, WireSource } from "../../formats/types.ts";
import { cardsOf } from "./cards.ts";

const kind = (of: string, title: string, more = {}): WireConnectionKind => ({ for: of, title, fields: [], ...more });
const one = (id: string, of: string, state: WireConnection["state"], more = {}): WireConnection => ({
  ...{ id, title: id, for: of, state, fields: {}, secrets: [], version: "1" },
  ...more,
});
const source = (id: string, reader: string | undefined = id): WireSource => ({ id, title: id, reader });

const kinds = [
  ...[kind("obs", "OBS Studio", { one: true }), kind("calendar", "Calendar"), kind("infopanel", "InfoPanel 2")],
  ...[kind("twitch", "Twitch", { one: true }), kind("acme.nas/box", "NAS")],
];
const asked = (connections: WireConnection[], more = {}) => ({
  // Where Rust Panel is belongs to the choice of the sensors.
  sources: [
    { id: "rust-panel", title: "Rust Panel" },
    source("clock"),
    source("media"),
    source("obs"),
    source("calendar"),
  ],
  counts: new Map([
    ["obs", 14],
    ["calendar", 5],
    ["clock", 1],
    ["pkg.acme.nas.cellar", 3],
  ]),
  states: { clock: { state: "ok" as const }, media: { state: "stopped" as const, say: "Windows says nothing." } },
  known: { connections, kinds },
  ...more,
});
const said = (all: ReturnType<typeof cardsOf>) =>
  all.map(({ title, group, about, help }) => [title, group, about, help].filter(Boolean).join(" | "));

it("puts what needs the user first, and gives each connection one card with what it brings", () => {
  const connections = [one("Studio", "obs", "ok"), one("Home", "calendar", "key"), one("cellar", "acme.nas/box", "ok")];
  const all = asked(connections);
  expect(said(cardsOf({ ...all, sources: [...all.sources, source("pkg.acme.nas.cellar")] }, true))).toEqual([
    "Home | needs | Calendar | Enter the key again.",
    "media | needs | Windows says nothing.",
    "Studio | connected | OBS Studio · 14 values",
    "cellar | connected | NAS · 3 values",
    "clock | connected | 1 value",
    "Twitch | free",
  ]);
});

it("gives each other PC with Rust Panel one card with its own values", () => {
  const [near, far] = [one("gaming", "sensors-pc", "ok"), one("attic", "sensors-pc", "wrong", { say: "No response." })];
  const counts = new Map([["sensors-pc.gaming", 40]]);
  const known = { connections: [near, far], kinds: [kind("sensors-pc", "Another PC")] };
  const sources = [source("sensors-pc.gaming", "sensors-pc"), source("sensors-pc.attic", "sensors-pc")];
  expect(said(cardsOf({ ...asked([]), sources, counts, known }, true))).toEqual([
    "attic | needs | Another PC | No response.",
    "gaming | connected | Another PC · 40 values",
  ]);
});

it("keeps apart what only isn't running, and says when a source stopped behind its connection", () => {
  const say = "OBS doesn't answer.";
  const connections = [one("Here", "obs", "wrong", { away: true, say }), one("Home", "calendar", "off")];
  const all = asked(connections, { away: new Set(["clock"]) });
  const now = said(cardsOf(all, true));
  expect(now).toContain(`Here | quiet | OBS Studio · ${say}`);
  expect(now).toContain("Home | quiet | Calendar");
  expect(now).toContain("clock | quiet");
  // On another PC it can be the address or the network: the user has to look.
  const far = said(cardsOf(asked([one("Far", "obs", "wrong", { say })]), true));
  expect(far).toContain(`Far | needs | OBS Studio | ${say}`);
  const stopped = asked([one("Home", "calendar", "ok")], {
    states: { calendar: { state: "stopped" as const, say: "It ended." } },
  });
  expect(said(cardsOf(stopped, true))).toContain("Home | needs | Calendar | It ended.");
});

it("shows what the sensors can come from only where they have no place of their own", () => {
  const has = (isApart: boolean) => cardsOf(asked([]), isApart).some(({ title }) => title === "InfoPanel 2");
  expect([has(true), has(false)]).toEqual([false, true]);
});

it("counts no values for one of several that share a source, and asks for a sign-in that was begun", () => {
  const connections = [one("Home", "calendar", "ok"), one("Club", "calendar", "ok")];
  const signsIn = one("Chat", "twitch", "waiting", { signIn: true, say: "Waiting for you to sign in." });
  const all = said(cardsOf(asked([...connections, signsIn]), true));
  expect(all).toContain("Home | connected | Calendar");
  expect(all).toContain("Chat | needs | Twitch | Waiting for you to sign in.");
});
