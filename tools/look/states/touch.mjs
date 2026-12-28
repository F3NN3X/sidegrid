// Setting up the touch of a display. What was touched is told all at once, so each state goes as far as its touches lead.
import { button, LONG, range } from "../made-up.mjs";

const pages = [{ id: "main", title: "Main" }];
const shown = { paired: true, page: "main", pages, locked: false, brightness: 80, island: true };
const displays = (title) => ({
  displays: [
    { id: "desk", title, connections: 1, ...shown },
    { id: "wall", title: "Wall", connections: 1, ...shown },
  ],
});
const file = (title, panel, other) => ({
  format: 1,
  displays: [
    { id: "desk", title, kind: "page", panel },
    { id: "wall", title: "Wall", kind: "page", panel: other },
  ],
});
const one = { port: "a", title: "Example Multi-Touch", usb: "222A:0001", driver: "WinUSB", ready: true };
const locked = { ...one, driver: "HidUsb", ready: false };
const two = { ...one, port: "b", title: LONG.slice(0, 80), usb: "1234:ABCD" };
const keyboard = { ...one, port: "c", title: "Example Keyboard", usb: "1111:2222" };
// Windows has it as several parts, and all of them with its own drivers.
const several = { ...one, driver: "usbccgp", ready: false };
const part = { ...one, driver: "usbccgp", ready: false, part: true };
const forty = range(40).map((i) => ({ ...(i % 3 ? one : two), port: `p${i}`, ready: i % 2 === 0 }));

const usb = (step, at, more) => ({ step, at, fingers: 1, usb: true, ...more });
const circles = [usb("circles 1 0", [0.15, 0.2]), usb("circles 1 1", [0.85, 0.2])];
const corners = [
  [0.1, 0.1],
  [0.9, 0.1],
  [0.9, 0.9],
  [0.1, 0.9],
];
const four = corners.map((at, i) => usb(`points 1 ${i}`, at));
const whole = { port: "a", turn: 0, points: corners.map((at) => ({ touch: at, at })) };

const answers = (screens, setup, { panel, other, title = "Desk panel", state } = {}) => ({
  "/api/displays": displays(title),
  "/api/files/displays": file(title, panel, other),
  "/api/monitors": { monitors: [] },
  "/api/touchscreens": { touchscreens: screens, displays: state ? [{ id: "desk", ...state }] : [] },
  "/api/displays/desk/setup": setup === "gone" ? "gone" : { pages: 1, touches: [], ...setup },
});
const until = (p) => p.getByRole("complementary", { name: "Details" });
const at = "screens/display/desk";
const press = (name) => (p) => button(p, name).click();
const opens = async (p) => {
  await p.getByRole("button", { name: /^(Set up touch|Go on with the set-up)$/ }).click();
  await p.getByRole("dialog").waitFor();
};
/** The set-up, at the step that these touchscreens and touches lead to. `says` is what can be read there. */
const step = (name, screens, setup, says, more) => ({
  ...{ name, at, until },
  answers: answers(screens, setup, more),
  act: async (p) => {
    await opens(p);
    await p.getByRole("dialog").getByText(says).first().waitFor();
  },
});
const isNot = async (p) => {
  await opens(p);
  await press("Nothing happens")(p);
};
const not = (name, screens, act = async () => {}) => ({
  ...{ name, at, until, answers: answers(screens, {}) },
  act: async (p) => {
    await isNot(p);
    await act(p);
  },
});
/** With what the app says to it. None: the question of Windows is still there. */
const back = (name, went, more = {}) => ({
  ...{ name: `back-${name}`, at, until, isInApp: true, ...more },
  answers: answers([one], {}, { panel: whole }),
  act: async (p) => {
    await press("Restore Windows driver")(p);
    if (went === undefined) return;
    await p.evaluate((went) => {
      window.__TAURI_INTERNALS__.invoke = (command) =>
        new Promise((done, failed) => {
          if (command !== "give_back_touchscreen" || went === "busy") return;
          if (went.includes(" ")) failed(went);
          else done(went);
        });
    }, went);
    await press("Restore driver")(p);
    await p.waitForTimeout(500);
  },
});
const details = (name, screens, more) => ({ name, at, until, answers: answers(screens, {}, more) });

const byHand = async (p) => {
  const fold = p.getByText("Manual adjustment", { exact: true });
  await fold.click();
  await p.getByRole("button", { name: "Four-point calibration only" }).scrollIntoViewIfNeeded();
};
const off = {
  ...answers([one], {}, { panel: whole }),
  "/api/touchscreens": { touchscreens: [one], displays: [{ id: "desk" }], off: true },
};

export const states = [
  details("none", [locked]),
  details("set", [one], { panel: whole, state: { state: "connected" } }),
  { ...details("by-hand", [one], { panel: whole, state: { state: "connected" } }), act: byHand },
  {
    ...details("by-hand-forgotten", [one], { panel: whole, state: { state: "connected" } }),
    act: async (p) => {
      await byHand(p);
      await p.getByRole("radio", { name: "90°" }).click();
      await p.getByText("Calibration cleared.").scrollIntoViewIfNeeded();
    },
  },
  { ...details("off", [one], { panel: whole }), answers: off },
  {
    ...step("off-set-up", [one], { off: true }, "to reconnect touchscreens"),
  },
  details("half", [one], { panel: { port: "a", turn: 90 } }),
  details("unplugged", [], { panel: whole, state: { state: "missing", since: 1_798_400_000_000 } }),
  details("moved", [{ ...one, port: "b" }], { panel: { ...whole, usb: one.usb }, state: { state: "missing" } }),
  details("replaced", [{ ...two, port: "a" }], { panel: { ...whole, usb: one.usb }, state: { state: "wrong" } }),
  {
    ...details("wrong-off", [one], {
      panel: whole,
      state: { state: "wrong", why: "Close other apps using the touchscreen" },
    }),
    act: press("Remove touch setup"),
  },
  { ...details("new", [locked]), at: `${at}/new` },
  details("windows-has", [locked], { panel: whole }),
  details("part", [part], { panel: whole }),
  details("not-open", [two], { panel: { ...whole, port: "b" } }),
  step("windows", [locked], {}, "Touch the circle"),
  step("closed", [locked], { pages: 0 }, "isn't open now"),
  step("gone", [locked], "gone", "The server doesn't answer"),
  step("long", [locked], { pages: 3 }, "is open 3 times", { title: LONG.slice(0, 60) }),
  step(
    "windows-done",
    [locked],
    { touches: [{ step: "windows 0 0", at: [0.5, 0.6], fingers: 1 }] },
    "nothing to set up",
  ),
  not("which-none", []),
  not("which", [locked, two], (p) => p.getByRole("radio").first().check()),
  not("which-forty", forty),
  { ...not("which-taken", [one]), answers: answers([one], {}, { other: whole }) },
  {
    ...not("which-taken-too", [locked, two]),
    answers: answers([locked, two, keyboard], {}, { other: { ...whole, port: "b" } }),
  },
  { ...not("which-far", [one]), answers: answers([one], { far: true }) },
  {
    ...not("which-unplugged", [locked, two]),
    act: async (p) => {
      await isNot(p);
      await p.route("**/api/touchscreens", (route) => route.fulfill({ json: { touchscreens: [two], displays: [] } }));
      await p.getByText("Not plugged in now").waitFor();
    },
  },
  not("driver", [locked]),
  not("driver-several", [several]),
  not("driver-part", [part]),
  {
    ...not("driver-mistaken", [locked]),
    act: async (p) => {
      await isNot(p);
      const now = { touchscreens: [locked, keyboard], displays: [] };
      await p.route("**/api/touchscreens", (route) => route.fulfill({ json: now }));
      await p.getByText("and that is another device").waitFor();
    },
  },
  {
    ...not("driver-unplugged", [locked]),
    act: async (p) => {
      await isNot(p);
      await p.route("**/api/touchscreens", (route) => route.fulfill({ json: { touchscreens: [], displays: [] } }));
      await p.getByText("isn't plugged in now").waitFor();
    },
  },
  step("circles", [one], { state: "connected" }, "1 of 2"),
  step("circles-two", [one, two], {}, "There are 2 touchscreens"),
  step("circles-fingers", [one], { touches: [{ ...circles[0], fingers: 2 }] }, "Use one finger at a time"),
  step("missing", [], { state: "missing" }, "Touchscreen not found", { panel: { port: "a", turn: 0 } }),
  step(
    "wrong",
    [one],
    { state: "wrong", why: "The touchscreen can't be opened. Another program may be reading it. (access denied)" },
    "can't be opened",
  ),
  {
    ...step("elsewhere", [one], {}, "in another window"),
    answers: {
      ...answers([one], {}),
      "/api/displays/desk/setup": { refuses: { status: 409, code: "elsewhere", say: "It is set up elsewhere." } },
    },
  },
  step("points", [one], { touches: [...circles, four[0]] }, "2 of 4"),
  step(
    "points-again",
    [one],
    { touches: [...circles, four[0], usb("points 1 1", [0.1, 0.1])] },
    "not the previous position",
  ),
  step("try", [one], { touches: [...circles, ...four] }, "Press the button"),
  step("try-missed", [one], { touches: [...circles, ...four, usb("try 1 0", [0.9, 0.9])] }, "beside the button"),
  step(
    "done",
    [one],
    { touches: [...circles, ...four, usb("try 1 0", [0.35, 0.62], { pressed: true })] },
    "Touch works",
  ),
  back("asks"),
  { ...back("browser"), isInApp: false },
  back("busy", "busy"),
  back("no", "no"),
  back("done", "done"),
  back("restart", "restart"),
  back("left", "left"),
  back("goes-on", "goes-on"),
  back(
    "failed",
    "Windows couldn't take the driver off. Unplug the touchscreen, plug it in again, and try it once more.",
  ),
];
