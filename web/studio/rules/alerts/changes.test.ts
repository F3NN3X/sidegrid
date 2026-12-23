// Nothing of an alert is lost in its editor: every alert of the fixtures, with each control left at what it says, is the same file. And what
// is changed is as it was with one undo.
import { expect, it } from "vitest";
import type { Alert, Alerts } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { back, diff, put as putParts } from "../../files/parts.ts";
import {
  addAlert,
  isFor,
  NONE,
  type OnAlert,
  onAlert,
  removeAlert,
  setBack,
  setCards,
  setFor,
  setForAny,
  setLook,
  setNotice,
  setPage,
  setQuiet,
  setScreens,
  showingAny,
} from "./changes.ts";
import { NOTIFICATION, READY } from "./ready.ts";

const FILES = import.meta.glob<string>(
  ["../../../../crates/sidegrid-formats/tests/fixtures/state/alerts.json", "../../../../docs/formats/alerts.md"],
  { eager: true, import: "default", query: "?raw" },
);
/** The page about the format has one too. */
const texts = Object.values(FILES).map((text) => /```json\n([\s\S]*?)\n```/.exec(text)?.[1] ?? text);
const files = texts.map((text) => JSON.parse(text) as Alerts);
/** What is ready to use goes the same way as what somebody made. */
const values = ["drives.c.load", "batteries.mouse.level"];
const ready = READY.reduce((doc, { make }) => addAlert(make(values, () => true) as Alert)(doc) ?? doc, NONE);
const all = [...files, addAlert(NOTIFICATION)(ready) as Alerts];
const alerts = all.flatMap((doc) => doc.alerts.map((alert): [string, Alert, Alerts] => [alert.id, alert, doc]));
const written = (doc: unknown) => JSON.stringify(doc);

it("has one of each kind", () => {
  expect(files).toHaveLength(2);
  const is = (one: (alert: Alert) => unknown) => expect(alerts.some(([, alert]) => one(alert))).toBe(true);
  for (const key of ["when", "notice", "until", "text", "look", "highlight", "go", "screens", "off"] as const)
    is((alert) => alert[key] !== undefined);
  expect(new Set(alerts.map(([, , doc]) => doc)).size).toBe(all.length);
});

it.each(alerts)("%s is the same file after its editor", (id, alert, doc) => {
  const { look = {}, notice, go, screens, highlight } = alert;
  const names = [...(notice?.apps ?? []), ...(notice?.without ?? [])];
  const same: OnAlert[] = [
    ...(["title", "severity", "when", "for", "until", "again", "text", "off"] as const).map(
      (key): OnAlert =>
        (now) =>
          put(now, key, now[key]),
    ),
    ...(["style", "at", "behind", "size", "seconds"] as const).map((key) => setLook(key, look[key]) as OnAlert),
    ...names.map((name) => setFor(name, notice !== undefined && isFor(notice, name))),
    ...(notice ? [setNotice("has", notice.has)] : []),
    setPage(go),
    ...(go ? [setBack(go.back === true)] : []),
    setScreens(screens ?? []),
    setCards(highlight),
  ];
  for (const change of same) expect(written(onAlert(id, change)(doc))).toBe(written(doc));

  const others: Change<Alerts>[] = [
    onAlert(id, setLook("size", "L") as OnAlert),
    onAlert(id, setPage({ page: "another", screen: "mine/desk" })),
    onAlert(id, setPage(undefined)),
    onAlert(id, setScreens(["mine/desk"])),
    onAlert(id, setCards("auto")),
    onAlert(id, (now) => put(now, "until", undefined)),
    ...(notice ? [onAlert(id, setFor("Another", !isFor(notice, "Another")))] : []),
    setQuiet({ from: "23:00", to: "06:00" }),
    removeAlert(id),
  ];
  for (const change of others) {
    const next = change(doc) as Alerts;
    expect(next).toBeDefined();
    expect(written(putParts(back(diff(doc, next)), next, true).doc)).toBe(written(doc));
  }
});

it("shows no program that nobody chose for it", () => {
  const after = (...changes: OnAlert[]) =>
    changes.reduce((now, change) => change(now) as Alert, { id: "new", ...NOTIFICATION } as Alert);
  // Whatever was allowed before for another one.
  expect(after(setFor("Signal", true, true)).notice).toEqual({ apps: ["Signal"] });
  expect(after(setFor("Signal", true, true), setFor("Mail", true, true)).notice).toEqual({ apps: ["Signal", "Mail"] });
  // Any is chosen on purpose, and then one more doesn't narrow it.
  const any = after(setForAny(true, ["Mail"], true));
  expect(any.notice).toEqual({});
  expect((setFor("Signal", true)(any) as Alert).notice).toEqual({});
  expect((setForAny(false, ["Mail", "Signal"])(any) as Alert).notice).toEqual({ apps: ["Mail", "Signal"] });
  const mail = after(setFor("Mail", true, true));
  expect(showingAny([any, mail], "Signal")).toEqual([any]);
});
