// What each row is changed with, or drawn by.
import type { ComponentType } from "react";
import { addressOf, NO_ADDRESS, typedFor } from "../files/sensor-address.ts";
import { Licences, News, Version, Website } from "./about.tsx";
import { Addresses } from "./addresses.tsx";
import { Backups, BringBackup, MakeBackup } from "./backups/backups.tsx";
import { type Control, fromList, line, lines, oneOf, onOff } from "./controls.tsx";
import { FirstStart } from "./first-start.tsx";
import { LANGUAGES } from "./languages.ts";
import { OffInWindows } from "./login.tsx";
import { Others, Port, Running } from "./network.tsx";
import { Report } from "./report.tsx";
import { Reset } from "./reset.tsx";
import type { Row, RowId } from "./rows.ts";
import { OwnGames } from "./safety/games.tsx";
import { Allowed, Started } from "./safety/programs.tsx";
import { Sites } from "./safety/sites.tsx";
import { Secure } from "./secure.tsx";
import { Terminal } from "./terminal.tsx";
import { Touchscreens } from "./touchscreens.tsx";
import { DataFolder, Fault, Log, Tasks, Tools } from "./trouble.tsx";
import { Channel, Updates } from "./updates.tsx";

type Way =
  /** With `isTall` the control has the whole width, under its name. */
  | { control: Control; isTall?: boolean; Whole?: undefined; Below?: ComponentType<{ value: unknown }> }
  /** It is drawn whole by this. */
  | {
      Whole: ComponentType<{ row: Row; isDebug: boolean }>;
      control?: undefined;
      isTall?: undefined;
      Below?: undefined;
    };

const AS_WINDOWS = "Use Windows setting";
const PLACE = /^https?:\/\/[A-Za-z0-9.-]{1,253}(:\d{1,5})?$/;

/** The start of a page's address, as the pages are asked for by it. */
function placeOf(typed: string) {
  const text = typed.trim();
  const whole = /^https?:\/\//i.test(text) ? text : `http://${text}`;
  const place = URL.canParse(whole) ? new URL(whole).origin : "";
  return PLACE.test(place) ? { value: place } : { why: "Enter a web address, for example http://192.168.1.20:8123." };
}

function nameOf(typed: string) {
  const value = typed.trim().toLowerCase();
  const isName = /^[a-z0-9.-]{1,253}$/.test(value);
  return isName ? { value } : { why: "Use only letters, numbers, dots and hyphens, for example desk.lan." };
}

export const WAYS: Record<RowId, Way> = {
  login: { control: onOff(false), Below: OffInWindows },
  open: { control: onOff(true) },
  tray: { control: onOff(true) },
  bounds: { control: onOff(true) },
  terminal: { Whole: Terminal },
  first: { Whole: FirstStart },
  mode: {
    control: oneOf("dark", [
      { value: "dark", title: "Dark" },
      { value: "light", title: "Light" },
      { value: "windows", title: AS_WINDOWS },
    ]),
  },
  zoom: {
    control: fromList(
      "100",
      [80, 90, 100, 110, 125, 150, 175, 200].map((size) => ({ value: String(size), title: `${size} %` })),
      Number,
    ),
  },
  temperature: {
    control: oneOf("C", [
      { value: "C", title: "°C" },
      { value: "F", title: "°F" },
    ]),
  },
  wind: {
    control: oneOf(
      "m/s",
      ["m/s", "km/h", "mph", "kn"].map((value) => ({ value, title: value })),
    ),
  },
  bits: {
    control: oneOf("B/s", [
      { value: "B/s", title: "Bytes" },
      { value: "bit/s", title: "Bits" },
    ]),
  },
  clock: {
    control: oneOf("windows", [
      { value: "windows", title: AS_WINDOWS },
      { value: "24", title: "24 hours" },
      { value: "12", title: "12 hours" },
    ]),
  },
  seconds: { control: onOff(true) },
  date: { control: fromList("", [{ value: "", title: AS_WINDOWS }, ...LANGUAGES]) },
  week: {
    control: fromList("windows", [
      { value: "windows", title: AS_WINDOWS },
      { value: "monday", title: "Monday" },
      { value: "sunday", title: "Sunday" },
      { value: "saturday", title: "Saturday" },
    ]),
  },
  server: { Whole: Running },
  restart: { control: onOff(true) },
  others: { Whole: Others },
  secure: { Whole: Secure },
  edit: { control: onOff(false) },
  port: { Whole: Port },
  addresses: { Whole: Addresses },
  names: { control: lines({ placeholder: "desk.lan", read: nameOf, what: "the name" }), isTall: true },
  pages: {
    control: lines({ placeholder: "http://192.168.1.20:8123", read: placeOf, what: "the place" }),
    isTall: true,
  },
  sensors: {
    control: line({
      placeholder: "Auto-detect",
      show: typedFor,
      read: (typed) => {
        const value = addressOf(typed);
        return value ? { value } : { why: NO_ADDRESS };
      },
    }),
  },
  touch: { control: onOff(true) },
  touchscreens: { Whole: Touchscreens },
  update: { Whole: Updates },
  channel: { control: (given) => <Channel {...given} /> },
  check: { control: onOff(true) },
  fetch: { control: onOff(false) },
  packages: { control: onOff(true) },
  backup: { Whole: MakeBackup },
  schedule: {
    control: oneOf("off", [
      { value: "off", title: "Off" },
      { value: "day", title: "Daily" },
      { value: "week", title: "Weekly" },
    ]),
  },
  keep: {
    control: fromList(
      "7",
      [3, 5, 7, 14, 30].map((count) => ({ value: String(count), title: String(count) })),
      Number,
    ),
  },
  backups: { Whole: Backups },
  bring: { Whole: BringBackup },
  scripts: { control: onOff(true) },
  programs: { control: onOff(false) },
  allowed: { Whole: Allowed },
  games: { control: onOff(false) },
  "own-games": { Whole: OwnGames },
  sites: { Whole: Sites },
  trial: { control: onOff(false) },
  starts: { Whole: Started },
  twitch: { control: onOff(false) },
  streamerbot: { control: onOff(false) },
  desktop: { control: onOff(false) },
  stream: { control: onOff(false) },
  agents: { control: onOff(false) },
  log: { Whole: Log },
  debug: { control: onOff(false) },
  tools: { Whole: Tools },
  tasks: { Whole: Tasks },
  report: { Whole: Report },
  folder: { Whole: DataFolder },
  fault: { Whole: Fault },
  reset: { Whole: Reset },
  version: { Whole: Version },
  news: { Whole: News },
  licences: { Whole: Licences },
  website: { Whole: Website },
};
