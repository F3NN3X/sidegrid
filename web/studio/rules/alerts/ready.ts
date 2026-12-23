// Alerts that are ready to use. Each is a start: what it says is changed as in any other. Pure.
import type { Alert } from "../../../formats/types.ts";

type Start = Omit<Alert, "id">;

export interface Ready {
  id: string;
  title: string;
  /** Of these values there are now, by their names. Undefined: this PC has nothing for it. */
  make: (values: readonly string[], isKnown: (value: string) => boolean) => Start | undefined;
}

const VALUE = "{alert.value}";
/** Longer than a moment, and it doesn't come again right after. */
const over = (value: string, above: number, below: number, seconds: number) => ({
  when: { value, above },
  for: seconds,
  until: { value, below },
  again: 300,
  text: VALUE,
});
const always = (start: unknown) => () => start as Start;
/** The first one in a list, such as a drive. */
const firstOf = (values: readonly string[], list: string, field: string) =>
  values.find((name) => name.startsWith(`${list}.`) && name.endsWith(`.${field}`) && name.split(".").length > 2);

export const READY: readonly Ready[] = [
  {
    id: "gpu",
    title: "Graphics card is hot",
    make: always({ title: "Graphics card is hot", severity: "warning", ...over("gpu.temp", 85, 80, 10) }),
  },
  {
    id: "cpu",
    title: "Processor is hot",
    make: always({ title: "Processor is hot", severity: "warning", ...over("cpu.temp", 90, 85, 10) }),
  },
  {
    id: "memory",
    title: "Memory is almost full",
    make: always({ title: "Memory is almost full", severity: "warning", ...over("mem.load", 90, 85, 30) }),
  },
  {
    id: "drive",
    title: "A drive is almost full",
    make(values) {
      const drive = firstOf(values, "drives", "load");
      if (!drive) return undefined;
      return { title: "A drive is almost full", severity: "warning", ...over(drive, 90, 88, 60) } as Start;
    },
  },
  {
    id: "fps",
    title: "Few pictures a second",
    make: always({
      title: "Few pictures a second",
      severity: "info",
      when: { all: ["game.running", { value: "game.fps", below: 30 }] },
      for: 5,
      // Without a game nobody says how many there are, and it would never be over.
      until: { any: ["!game.running", { value: "game.fps", above: 40 }] },
      again: 300,
      text: "{game.fps}",
    }),
  },
  {
    id: "network",
    title: "The network is gone",
    make: always({
      title: "The network is gone",
      severity: "warning",
      when: { value: "ping.state", is: ["no-answer", "no-network"] },
      for: 20,
      text: VALUE,
    }),
  },
  {
    id: "agents",
    title: "A coding agent waits",
    make: always({
      title: "A coding agent waits",
      severity: "info",
      when: { value: "agents.waiting", above: 0 },
      text: "Waiting for an answer: {alert.value}",
    }),
  },
  {
    id: "battery",
    title: "A battery is low",
    make(values) {
      const battery = firstOf(values, "batteries", "level");
      if (!battery) return undefined;
      return {
        title: "A battery is low",
        severity: "warning",
        when: { value: battery, below: 15 },
        until: { value: battery, above: 25 },
        text: VALUE,
      };
    },
  },
  {
    id: "source",
    title: "A source has stopped",
    make(_, isKnown) {
      // One that was never there would be missed at once.
      const value = ["cpu.temp", "gpu.temp", "cpu.load", "mem.load"].find(isKnown);
      if (!value) return undefined;
      return { title: "A source has stopped", severity: "warning", when: { value, missing: true }, for: 30 };
    },
  },
];

/** A notification of Windows'. Which programs is the user's to say, and none is said yet. */
export const NOTIFICATION: Start = {
  title: "Notification",
  severity: "info",
  notice: { apps: [] },
  text: "{notice.app}: {notice.title} {notice.text}",
};
