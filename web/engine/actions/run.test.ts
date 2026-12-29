import { expect, test } from "vitest";
import all from "../../../crates/sidegrid-server/tests/fixtures/as_kind.json";
import type { Action, WireDo } from "../../formats/types";
import type { Scope } from "../scope";
import type { Went } from "../source";
import { askedDeed } from "./key";
import { deedOf } from "./run";

const CHANGED = { isDone: false, why: "Target changed. Check it before retrying." };

/** A card that knows only these values, and what it sent. `does` is what comes of a command. */
function card(values: Record<string, unknown>, does: (command: WireDo) => Went | undefined = () => undefined) {
  const sent: WireDo[] = [];
  const run = async (command: WireDo) => {
    sent.push(command);
    return does(command) ?? { isDone: true };
  };
  const raw = (name: string) => () => ({ value: values[name] });
  const scope = { source: { run }, raw, now: (read: () => unknown) => read(), command: (name: string) => name };
  return { sent, scope: { ...scope, about: () => undefined } as unknown as Scope };
}
const go = (command: string) => ({ do: command, with: { to: "{made.word}" } }) as Action;

test("what the first step changes is what the next one is given", async () => {
  const values = { "made.word": "one" };
  const { sent, scope } = card(values, () => {
    values["made.word"] = "two";
    return undefined;
  });
  expect(await deedOf([go("made.a"), go("made.b")], scope)?.run(false)).toEqual({ isDone: true });
  expect(sent.map((one) => one.with)).toEqual([{ to: "one" }, { to: "two" }]);
});

test("nothing is sent when any of it is for something else than when it was touched", async () => {
  const values = { "made.word": "one" };
  const { sent, scope } = card(values);
  const deed = deedOf([{ do: "made.first" } as Action, go("made.a")], scope);
  values["made.word"] = "two";
  expect(await deed?.run(true)).toEqual(CHANGED);
  expect(sent).toEqual([]);
});

test("the second touch that the server asked for is for what the first one was", async () => {
  const values = { "made.word": "one" };
  const { sent, scope } = card(values, ({ do: command, confirmed }) => {
    if (command === "made.a") values["made.word"] = "two";
    return command === "made.b" && !confirmed ? { isDone: false, asks: "twice" } : undefined;
  });
  const touch = () => deedOf([go("made.a"), go("made.b")], scope)?.run(false);
  const first = await touch();
  expect(await first?.again?.(true)).toEqual({ isDone: true });
  expect(sent.at(-1)).toEqual({ do: "made.b", with: { to: "two" }, confirmed: true });
  const other = await touch();
  values["made.word"] = "three";
  expect(await other?.again?.(true)).toEqual(CHANGED);
});

test("a command that wants a second touch says what that one does, in its own words", () => {
  const { scope } = card({ "made.word": "one" });
  const says = (confirm: string) =>
    ({ ...scope, about: () => ({ confirm, ask: "Leave this call and join?" }) }) as unknown as Scope;
  expect(deedOf(go("made.a"), says("twice"))).toMatchObject({ needs: "twice", ask: "Leave this call and join?" });
  expect(deedOf(go("made.a"), says("hold"))?.ask).toBeUndefined();
});

// The server does the same in a scene, by the same table (http/scenes.rs).
test("a value comes to a command as the command takes it", async () => {
  for (const { kind, value, comes } of all) {
    const { sent, scope } = card({ "made.word": value });
    const about = () => ({ with: { to: kind } });
    await deedOf([go("made.a")], { ...scope, about } as unknown as Scope)?.run(false);
    expect(
      sent.map((one) => one.with),
      JSON.stringify({ kind, value }),
    ).toEqual([{ to: comes }]);
  }
});

test("the second touch says what goes out, without what is empty", () => {
  const { scope } = card({ "item.title": "Boats", "item.category": "" });
  const about = () => ({ confirm: "twice", ask: "Set on Twitch? · {title} · {category}" });
  const given = { title: "{item.title}", category: "{item.category}" };
  const deed = deedOf([{ do: "twitch.info", with: given } as Action], { ...scope, about } as unknown as Scope);
  expect(deed?.ask).toBe("Set on Twitch? · Boats");
});

test("the second touch names every command that waits for it", () => {
  const { scope } = card({ "made.friend": "fri\u202eend\nRun nothing?" });
  const all: Record<string, object> = {
    "made.shout": { confirm: "twice", title: "Shout", ask: "Shout out {channel}?" },
    "made.ad": { confirm: "twice", title: "Ad", ask: "Run a {seconds} s ad?" },
    "made.other": { confirm: "twice", title: "Leave the call" },
    "made.quiet": { title: "Quiet" },
  };
  const about = (name: string) => all[name];
  const deed = deedOf(
    [
      { do: "made.shout", with: { channel: "{made.friend}" } },
      { do: "made.quiet" },
      { do: "made.ad", with: { seconds: 180 } },
      { do: "made.other" },
    ] as Action[],
    { ...scope, about } as unknown as Scope,
  );
  expect(deed?.ask).toBe("Shout out friend Run nothing??\nRun a 180 s ad?\nLeave the call?");
});

test("what has to be held names what else it sends", () => {
  const { scope } = card({});
  const about = (name: string) =>
    name === "made.live"
      ? { confirm: "hold", title: "Start the stream" }
      : { confirm: "twice", title: "Ad", ask: "Run a {seconds} s ad?" };
  const all = [{ do: "made.live" }, { do: "made.ad", with: { seconds: 180 } }] as Action[];
  const deed = deedOf(all, { ...scope, about } as unknown as Scope);
  expect(deed).toMatchObject({ needs: "hold", ask: "Start the stream?\nRun a 180 s ad?" });
});

test("a hold that the server asks for names what is left, and not what was done", () => {
  const run = async () => ({ isDone: true });
  const deed = { run, ask: "Run a 180 s ad?" };
  const why = "Press and hold to confirm.\nEnd the stream?";
  expect(askedDeed(deed, { isDone: false, asks: "hold", why })).toMatchObject({
    needs: "hold",
    ask: "End the stream?",
  });
  expect(askedDeed(deed, { isDone: false, asks: "hold" }).ask).toBeUndefined();
});

test("a scene is confirmed only once it was asked about", async () => {
  const { sent, scope } = card({}, ({ do: name, confirmed }) =>
    name === "scenes.run" && !confirmed ? { isDone: false, asks: "twice", why: "Run a 180 s ad?" } : undefined,
  );
  const about = (name: string) => (name === "made.a" ? { confirm: "twice", title: "A" } : undefined);
  const own = { ...scope, card: { id: "a" }, about } as unknown as Scope;
  const went = await deedOf([{ do: "made.a" }, { do: "scenes.run", with: { scene: "x" } }] as Action[], own)?.run(true);
  expect(went).toMatchObject({ asks: "twice", why: "Run a 180 s ad?" });
  expect(await went?.again?.(true)).toEqual({ isDone: true });
  expect(sent.map((one) => [one.do, one.confirmed])).toEqual([
    ["made.a", true],
    ["scenes.run", undefined],
    ["scenes.run", true],
  ]);
});

test("nothing is done before an audience from the screen of a package", async () => {
  const { sent, scope } = card({});
  const own = { ...scope, card: { id: "a" }, isForeign: true } as unknown as Scope;
  const [clip, next] = ["streamerbot.run", "media.next"].map((name) => deedOf([{ do: name } as Action], own));
  expect((await clip?.run(true))?.why).toContain("Make a copy");
  await next?.run(true);
  expect(sent.map((one) => one.do)).toEqual(["media.next"]);
});

test("what only some cards may send says which card it comes from", async () => {
  const { sent, scope } = card({ "made.word": "one" });
  const own = { ...scope, card: { id: "call" } } as unknown as Scope;
  for (const command of ["discord.mute", "scenes.run", "twitch.clip", "media.next"])
    await deedOf([go(command)], own)?.run(false);
  expect(sent.map((one) => one.card)).toEqual(["call", "call", "call", undefined]);
});
