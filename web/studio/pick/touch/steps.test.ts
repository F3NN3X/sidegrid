// The set-up of a touchscreen with touches as the one that was recorded gives them, and with those that go wrong.
import { expect, test } from "vitest";
import { type Lay, laid, layOf, offBy, type Place, pointsOf } from "./lay.ts";
import * as steps from "./steps.ts";

const screen = (port: string, ready = true) => ({ port, usb: "222A:0001", ready });
const [ONE, TWO] = [screen("one"), screen("two")];
const usb = (at: Place, more: Partial<steps.Touch> = {}): steps.Touch => ({
  step: "",
  at,
  fingers: 1,
  usb: true,
  ...more,
});
/** Where the display shows the circle now. */
const circle = (now: steps.Now) => steps.shown(now).at as Place;
const LAYS = ([0, 90, 180, 270] as const).flatMap((turn) => [false, true].map((flipX) => ({ turn, flipX })));
/** Where the glass itself says that a finger is, when it lies like this. */
function raw(at: Place, lay: Lay): Place {
  const [x, y] = [lay.flipX ? 1 - at[0] : at[0], at[1]];
  return { 0: [x, y], 90: [y, 1 - x], 180: [1 - x, 1 - y], 270: [1 - y, x] }[lay.turn] as Place;
}

test("two circles say how the glass lies, whichever way that is, and four where each touch is", () => {
  for (const lay of LAYS) {
    let now = steps.begin(undefined, [ONE]);
    expect(now.step).toBe("circles");
    // A finger is never right in the middle.
    const beside = ([x, y]: Place): Place => [x + 0.03, y - 0.04];
    expect(laid(raw([0.2, 0.7], lay), lay).map((part) => part.toFixed(3))).toEqual(["0.200", "0.700"]);
    for (let i = 0; i < 2; i++) now = steps.touched(now, usb(raw(beside(circle(now)), lay)));
    expect(now.step).toBe("points");
    expect(now.panel).toEqual({ port: "one", usb: ONE.usb, turn: lay.turn, ...(lay.flipX && { flipX: true }) });
    for (let i = 0; i < 4; i++) now = steps.touched(now, usb(beside(circle(now))));
    expect(now.step).toBe("try");
    expect(now.panel?.points?.map(({ at }) => at)).toEqual([
      [0.1, 0.1],
      [0.9, 0.1],
      [0.9, 0.9],
      [0.1, 0.9],
    ]);
    now = steps.touched(now, usb(circle(now), { pressed: true }));
    expect(now.step).toBe("done");
    expect(steps.kept(now)).toEqual(now.panel);
  }
});

test("a touch that is wrong counts for nothing", () => {
  let now = steps.begin(undefined, [ONE]);
  const stays = (touch: steps.Touch, took: number) => {
    const next = steps.touched(now, touch);
    expect([next.step, next.took.length]).toEqual([now.step, took]);
    expect(next.said).toBeTruthy();
    expect(steps.shown(next).about).toContain(next.said);
  };
  stays(usb([0.15, 0.2], { fingers: 2 }), 0);
  now = steps.touched(now, usb([0.15, 0.2]));
  stays(usb([0.16, 0.21]), 1);
  // Both near each other, or one in the middle: no way of lying fits that.
  stays(usb([0.5, 0.5]), 0);
  now = steps.touched(now, usb([0.85, 0.2]));
  stays(usb([0.5, 0.5]), 0);
  now = steps.touched(now, usb([0.1, 0.1]));
  stays(usb([0.1, 0.1]), 1);
  now = steps.touched(steps.touched(now, usb([0.9, 0.1])), usb([0.9, 0.9]));
  // Near its circle, but the others say it was somewhere else.
  stays(usb([0.25, 0.8]), 0);
  stays({ ...usb([0.1, 0.9]), usb: false }, 3);
  now = steps.touched(now, usb([0.1, 0.9]));
  stays(usb([0.36, 0.6]), 0);
  stays(usb([0.9, 0.9]), 0);
  const same: Place[] = [
    [0.5, 0.5],
    [0.505, 0.5],
    [0.9, 0.9],
    [0.895, 0.9],
  ];
  expect(pointsOf(same, same)).toBeUndefined();
  expect(layOf([same[0], same[1]], [same[2], same[2]])).toBeUndefined();
});

const locked = (one: steps.Touchscreen) => ({ ...one, ready: false });
/** Where it is once it was said that nothing happens. */
const asks = (free: steps.Touchscreen[]) => steps.notWindows(steps.begin(undefined, free.map(locked)), free);
/** What is saved of one that was set up before. */
const POINTS = pointsOf(
  [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ],
  [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ],
);
const SAVED = { port: "one", turn: 90 as const, points: POINTS };

test("it goes on where it stopped, and with whatever touchscreens there are", () => {
  const own = locked(ONE);
  let now = steps.begin(undefined, [own]);
  expect(now.step).toBe("windows");
  expect(steps.touched(now, { step: "", at: [0.5, 0.5], fingers: 1, usb: false })).toMatchObject({
    step: "done",
    isWindows: true,
  });
  now = steps.notWindows(now, [own]);
  expect(now.step).toBe("driver");
  // Unplugged for a moment.
  expect(steps.listed(now, [])).toBe(now);
  now = steps.listed(now, [ONE]);
  expect(now).toMatchObject({ step: "circles", ports: ["one"] });
  // Its driver is Windows' own again.
  expect(steps.listed(now, [own]).step).toBe("driver");
  expect(steps.shown(now, { state: "missing" }).say).toBe("Touchscreen not found");
  expect(steps.back(now).step).toBe("windows");

  expect(asks([]).step).toBe("which");
  expect(steps.listed(asks([]), [ONE]).step).toBe("circles");
  now = asks([own, TWO]);
  expect(now.step).toBe("which");
  now = steps.choose(now, "two", [own, TWO]);
  expect(now).toMatchObject({ step: "circles", ports: ["two"] });
  // Back to the list, which stays until one is chosen, and from there to the first question.
  now = steps.listed(steps.back(now), [TWO]);
  expect(now.step).toBe("which");
  expect(steps.back(now).step).toBe("windows");
  // All are read, also one that comes later, and then only the one that was touched. When the circles don't fit, it can be any again.
  now = steps.listed(steps.begin(undefined, [ONE]), [ONE, TWO]);
  expect(steps.shown(now)).toMatchObject({ panel: { port: "one" } });
  const three = screen("three");
  now = steps.listed(steps.begin(undefined, [ONE, TWO]), [TWO, three, locked(screen("four"))]);
  const any = steps.shown(now);
  expect([any.ports, any.panel]).toEqual([["one", "two", "three"], undefined]);
  expect(steps.touched(now, usb([0.15, 0.2], { port: "four" }))).toBe(now);
  now = steps.touched(now, usb([0.15, 0.2], { port: "two" }));
  expect(steps.shown(now)).toMatchObject({ panel: { port: "two" }, step: "circles 2 1" });
  expect(steps.shown(now).ports).toBeUndefined();
  expect(steps.touched(now, usb([0.85, 0.2], { port: "two" })).panel?.port).toBe("two");
  expect(steps.shown(steps.touched(now, usb([0.5, 0.5], { port: "two" })))).toMatchObject({
    ports: any.ports,
    step: any.step,
  });

  const half = { port: "one", turn: 90 } as const;
  expect(steps.begin(half, [ONE])).toMatchObject({ step: "points", panel: half });
});

test("of two touchscreens the one that stays plugged in isn't taken for the one that is meant", () => {
  const both = [locked(ONE), locked(TWO)];
  let now = asks(both);
  for (const free of [[both[1]], [TWO], [], [both[1]]]) {
    now = steps.listed(now, free);
    expect(now.step).toBe("which");
  }
  expect(steps.gone(now, [both[1]])).toEqual([both[0]]);
  now = steps.listed(now, both);
  now = steps.choose(now, "one", both);
  expect(now).toMatchObject({ step: "driver", ports: ["one"] });
  // Also the chosen one is waited for, and closed or not makes no difference.
  now = steps.listed(now, [both[1]]);
  now = steps.resume(steps.remembered(now, undefined), undefined, [both[1]], [both[1]]);
  expect(now).toMatchObject({ step: "driver", ports: ["one"] });
  expect(steps.listed(now, [ONE, both[1]])).toMatchObject({ step: "circles", ports: ["one"] });
});

test("one that got the driver by mistake is known until it is given back, and another display's never is one", () => {
  const usb = "046D:C52B";
  const [mouse, part] = [
    { ...screen("mouse"), usb },
    { ...screen("keys", false), usb, part: true },
  ];
  const both = [locked(ONE), TWO];
  let now = steps.choose(asks(both), "one", both);
  expect(steps.mistaken(steps.listed(now, both), both)).toBeUndefined();
  now = steps.listed(now, [...both, part]);
  expect(steps.mistaken(now, [...both, part])).toEqual(part);
  now = steps.resume(steps.remembered(now, undefined), undefined, [...both, part], [...both, part]);
  expect(steps.mistaken(now, [...both, part])).toEqual(part);
  expect(steps.mistaken(now, both)).toBeUndefined();
  // Another one, and then the right one: the first question isn't who that is.
  now = steps.listed(now, [...both, mouse]);
  now = steps.listed(now, [ONE, TWO, mouse]);
  expect(now).toMatchObject({ step: "circles", ports: ["one"] });
  expect(steps.mistaken(now, [ONE, TWO, mouse])).toEqual(mouse);
  // Nothing is plugged in, so it begins anew, and still knows it.
  now = steps.resume(steps.remembered(now, undefined), undefined, [], []);
  expect(now.step).toBe("windows");
  expect(steps.mistaken(now, [mouse])).toEqual(mouse);
  // The one that this display had before is no mistake either, when it is plugged in again.
  now = steps.listed(steps.begin(SAVED, []), []);
  now = steps.choose(steps.another(now), "two", [locked(TWO)]);
  now = steps.listed(now, [ONE, locked(TWO)]);
  expect(steps.mistaken(now, [ONE, locked(TWO)])).toBeUndefined();
});

test("the right one in another socket is no mistake, and is gone on with", () => {
  const both = [locked(ONE), TWO];
  const now = steps.choose(asks(both), "one", both);
  const moved = [{ ...ONE, port: "elsewhere" }, TWO];
  expect(steps.listed(now, moved)).toMatchObject({ step: "circles", ports: ["elsewhere"], wrong: [] });
  // One just like it got the driver: the one that is meant still waits for its own.
  const twin = [...both, { ...ONE, port: "elsewhere" }];
  expect(steps.listed(now, twin)).toMatchObject({ step: "driver", ports: ["one"], wrong: [] });
});

test("one that another display has is taken over only at the last step, and nothing of another device is this PC's", () => {
  const all = [ONE, TWO];
  const free = [TWO];
  const asked = steps.another(steps.begin(undefined, free));
  let now = steps.takeOver(asked, "one", all);
  expect(now).toMatchObject({ step: "circles", ports: ["one"], over: "one" });
  const could = steps.open(now, free, all);
  expect(could).toEqual(all);
  const closed = (now: steps.Now) => steps.resume(steps.remembered(now, undefined), undefined, free, all);
  for (let i = 0; i < 6; i++) {
    now = steps.listed(steps.touched(closed(now), usb(circle(now))), could);
    expect(steps.kept(now)).toBeUndefined();
  }
  // The other one keeps it when this one doesn't go through with it.
  expect(steps.open(steps.another(now), free, all)).toBe(free);
  expect(steps.choose(steps.another(now), "two", free).over).toBeUndefined();
  now = steps.touched(now, usb(circle(now), { pressed: true }));
  expect(now).toMatchObject({ step: "done", over: "one" });
  expect(steps.kept(now)?.port).toBe("one");

  expect(steps.elsewhere(steps.begin(undefined, all)).step).toBe("windows");
  expect(steps.notWindows(steps.elsewhere(steps.begin(undefined, all)), []).step).toBe("which");
});

test("another touchscreen where the old one was begins anew, and the old one's settings stay until it is through", () => {
  const own = { ...SAVED, usb: ONE.usb };
  const other = { ...ONE, usb: "1234:ABCD" };
  expect(steps.isReplaced(own, [other])).toBe(true);
  // One that was set up before it had numbers is whichever is there.
  expect([steps.isReplaced(SAVED, [other]), steps.isReplaced(own, [ONE]), steps.isReplaced(own, [])]).toEqual([
    ...[false, false, false],
  ]);
  expect(steps.begin(own, [locked(other)])).toMatchObject({ step: "windows", before: "one" });
  let now = steps.begin(own, [other]);
  for (let i = 0; i < 6; i++) {
    now = steps.touched(now, usb(circle(now)));
    expect(steps.kept(now)).toBeUndefined();
  }
  now = steps.touched(now, usb(circle(now), { pressed: true }));
  expect(steps.kept(now)).toMatchObject({ port: "one", usb: other.usb, turn: 0 });
  // Exchanged in the middle: what was touched on the other one is over.
  const half = steps.listed(steps.begin({ port: "one", usb: ONE.usb, turn: 90 }, [ONE]), []);
  expect(half.step).toBe("points");
  expect(steps.listed(half, [other])).toMatchObject({ step: "circles", took: [] });
  // On another monitor it is asked again though it looks the same.
  expect(steps.anew(own, [locked(ONE)])).toMatchObject({ step: "windows", before: "one" });
  expect(steps.kept(steps.anew(own, [ONE]))).toBeUndefined();
});

test("the same one in another socket is offered only when there is no doubt which it is", () => {
  const own = { ...SAVED, usb: ONE.usb };
  const [there, twin] = [
    { ...ONE, port: "there" },
    { ...ONE, port: "twin" },
  ];
  expect(steps.movedTo(own, [there], [there])).toBe(there);
  for (const all of [[], [ONE, there], [there, twin], [{ ...there, usb: "1234:ABCD" }]])
    expect(steps.movedTo(own, all, all)).toBeUndefined();
  // Another display has what is at the old place, or the one that looks like it.
  expect(steps.movedTo(own, [there], [there, ONE])).toBeUndefined();
  expect(steps.movedTo(own, [], [there])).toBeUndefined();
  expect(steps.movedTo(SAVED, [there], [there])).toBeUndefined();
  let now = steps.listed(steps.begin(own, [ONE]), [there]);
  expect(steps.movedIn(now, [there])).toBe(there);
  expect(steps.movedIn(now, [ONE, there])).toBeUndefined();
  now = steps.listed(steps.moveTo(now, "there"), [there]);
  expect(now).toMatchObject({ step: "circles", ports: ["there"], before: "there" });
  expect(steps.kept(now)).toBeUndefined();
});

test("back from the only free one leads to the list when another display has one too", () => {
  const [free, taken] = [[ONE], TWO];
  for (const one of [ONE, locked(ONE)]) {
    const now = steps.notWindows(steps.begin(undefined, [locked(ONE)]), [one]);
    const back = steps.listed(steps.back(now, [one, taken]), [one]);
    expect(back).toMatchObject({ step: "which", isAsked: true });
    expect(steps.takeOver(back, "two", [one, taken])).toMatchObject({ step: "circles", ports: ["two"], over: "two" });
    expect(steps.back(now, [one]).step).toBe("windows");
  }
  const both = steps.begin(undefined, [...free, taken]);
  expect(steps.back(both, [ONE, TWO]).step).toBe("which");
});

test("a panel without points is a set-up that was stopped only where one was", () => {
  const half = { port: "one", turn: 90 } as const;
  const now = steps.begin(half, [ONE]);
  expect(steps.isStopped(steps.remembered(now, half), half)).toBe(true);
  expect(steps.isStopped(steps.remembered(now, half), { ...half, turn: 180 })).toBe(false);
  expect(steps.isStopped(null, half)).toBe(false);
  expect(steps.isStopped(steps.remembered(steps.begin(SAVED, [ONE]), SAVED), SAVED)).toBe(false);
});

test("what was saved stays until all of it is done again, on every way there", () => {
  const all = [ONE, TWO];
  const begun = steps.begin(SAVED, all);
  const closed = (now: steps.Now) => steps.resume(steps.remembered(now, SAVED), SAVED, all, all);
  const lost = steps.listed(steps.listed(begun, [locked(ONE), TWO]), all);
  const chosen = steps.choose(steps.another(begun), "two", all);
  const first = steps.notWindows(steps.back(begun), all);
  for (const [way, port] of [
    [begun, "one"],
    [lost, "one"],
    [chosen, "two"],
    [closed(chosen), "two"],
    [steps.again(begun), "one"],
    [first, "one"],
  ] as const) {
    let now: steps.Now = way;
    const stays = () => expect([now.ports[0], steps.kept(now)]).toEqual([port, undefined]);
    stays();
    for (let i = 0; i < 2; i++) now = steps.touched(now, usb(circle(now), { port }));
    expect(now.step).toBe("points");
    stays();
    now = closed(steps.pointsAgain(now));
    for (let i = 0; i < 4; i++) now = steps.touched(now, usb(circle(now)));
    now = closed(now);
    expect(now.step).toBe("try");
    stays();
    now = steps.touched(now, usb(circle(now), { pressed: true }));
    expect(steps.kept(now)?.points).toHaveLength(4);
    expect(steps.remembered(now, SAVED)).toBe("");
  }
  // At the last step also what was saved right away is gone on with, but not once the display has something else.
  let now = steps.begin(undefined, [ONE]);
  for (let i = 0; i < 6; i++) now = steps.touched(now, usb(circle(now)));
  const text = steps.remembered(now, undefined);
  expect(steps.resume(text, steps.kept(now), [ONE], [ONE]).step).toBe("try");
  expect(steps.resume(text, SAVED, [ONE], [ONE]).step).toBe("circles");
  expect(steps.resume(text, undefined, [ONE], [ONE]).step).toBe("circles");
  // Another display has it now.
  expect(steps.resume(text, steps.kept(now), [], [ONE])).toMatchObject({ step: "circles", took: [] });
  expect(steps.resume("not", undefined, [], []).step).toBe("windows");
});

test("only the four circles are touched again, and what was set by hand stays", () => {
  const own = { ...SAVED, usb: ONE.usb, flipY: true };
  let now = steps.onlyFour(own, [ONE]);
  const lies = { port: "one", usb: ONE.usb, turn: 90, flipY: true };
  expect(now).toMatchObject({ step: "points", panel: lies });
  // Read without the old ones, or a touch would be told where they put it.
  expect(steps.shown(now).panel).toEqual(lies);
  for (let i = 0; i < 4; i++) now = steps.touched(now, usb(circle(now), { size: [1920, 550] }));
  expect([now.step, steps.kept(now)]).toEqual(["try", undefined]);
  now = steps.touched(now, usb(circle(now), { pressed: true }));
  expect(steps.kept(now)).toMatchObject(lies);
  expect(now.off).toBeCloseTo(0);
  // One of them 40 px beside its circle: that is between all four.
  const beside: Place[] = [
    [0.1 + 40 / 1000, 0.1],
    [0.9, 0.1],
    [0.9, 0.9],
    [0.1, 0.9],
  ];
  expect(offBy(beside, [1000, 500])).toBeCloseTo(10);
});

test("without the four circles it is through all the same", () => {
  let now = steps.begin({ port: "one", usb: ONE.usb, turn: 90 }, [ONE]);
  const saved = steps.kept(now) as { port: string };
  expect(steps.isStopped(steps.remembered(now, saved), saved)).toBe(true);
  now = steps.touched(steps.withoutFour(now), usb(circle(steps.withoutFour(now)), { pressed: true }));
  expect(steps.kept(now)).toMatchObject(saved);
  expect(steps.isStopped(steps.remembered(now, saved), saved)).toBe(false);
});

test("while the settings let nothing be read, the display says so and no touch counts for a step", () => {
  const now = steps.begin(undefined, [ONE]);
  const { step, say, at } = steps.shown(now, { off: true });
  expect([step === steps.shown(now).step, say, at]).toEqual([false, "Reading touchscreens over USB is off", undefined]);
});

test("a set-up that was closed doesn't take back what was swapped by hand since", () => {
  const saved = { port: "one", usb: ONE.usb, turn: 90 as const };
  const text = steps.remembered(steps.begin(saved, [ONE]), saved);
  // As they were written before top and bottom counted.
  expect(JSON.parse(text).saved).toBe(JSON.stringify(["one", 90, false, [], ONE.usb]));
  expect(steps.isStopped(text, saved)).toBe(true);
  const swapped = { ...saved, flipY: true };
  expect(steps.isStopped(text, swapped)).toBe(false);
  expect(steps.resume(text, swapped, [ONE], [ONE]).panel).toEqual(swapped);
});
