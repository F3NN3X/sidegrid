// Rules for the island that are ready to switch on. Each is a start: it is changed as any other then. Pure.
import type { IslandRule } from "../../../formats/types.ts";

export interface Ready {
  rule: IslandRule;
  /** What stands on the island then, in a few words: whoever sees the display reads it. */
  about: string;
  /** The id of another one that is switched on with it. */
  also?: string;
}

const key = (icon: string, command: string, when?: unknown) => ({
  button: "",
  icon,
  tap: { do: command },
  ...(when !== undefined && { if: when }),
});
const timerIs = (is: string | string[]) => ({ value: "timer.state", is });
/** The sessions of agents that are at this. */
const sessions = (is: string) => ({
  repeat: "agents.sessions",
  where: { value: "item.state", is },
  as: {
    row: [
      { text: "{item.name}", grow: 1 },
      { text: "{item.agent}", style: "label" },
    ],
    gap: 10,
  },
  gap: 4,
  limit: 3,
  grow: 1,
});

const music = {
  row: [
    { image: "media.cover", letters: "{media.title}", style: "cover", ratio: "1/1" },
    {
      col: [
        { text: "{media.title}", style: "title", lines: 2 },
        { text: "{media.artist}", style: "label", if: "media.artist" },
        { bar: "media.position", size: "S", do: "media.seek", if: "media.length" },
      ],
      gap: 4,
      grow: 1,
      justify: "center",
    },
    key("pause", "media.play"),
    key("next", "media.next"),
  ],
  gap: 10,
  align: "center",
};
const timer = {
  row: [
    {
      col: [
        { number: "timer.left", size: "XL" },
        { bar: "timer.left", size: "S" },
      ],
      gap: 4,
      grow: 1,
      justify: "center",
    },
    key("pause", "timer.pause", timerIs("running")),
    key("play", "timer.pause", timerIs("paused")),
    key("close", "timer.stop"),
  ],
  gap: 10,
  align: "center",
};
const countdown = {
  col: [
    { text: "{countdown.next}", style: "title", lines: 2 },
    { text: "{countdown.next.at:d}d {countdown.next.at:h}h {countdown.next.at:m}m {countdown.next.at:s}s", size: "L" },
    { text: "{countdown.next.at:date}, {countdown.next.at:clock}", style: "label" },
  ],
  gap: 4,
  justify: "center",
};
const onAir = {
  row: [
    { lamp: "onair.auto.state" },
    {
      col: [
        { text: "{onair.auto.state}", style: "title" },
        {
          text: "Live since {onair.auto.since:short}",
          style: "label",
          if: { all: ["onair.auto.streaming", "onair.auto.since"] },
        },
        {
          text: "Recording since {onair.auto.recording-since:short}",
          style: "label",
          if: { all: ["onair.auto.recording", "onair.auto.recording-since"] },
        },
      ],
      gap: 2,
      grow: 1,
      justify: "center",
    },
  ],
  gap: 12,
  align: "center",
};
const appointment = {
  col: [
    { text: "{calendar.next}", style: "title", lines: 2 },
    { text: "{calendar.next.at:clock}, {calendar.next.at:until}", style: "label" },
    { bar: "calendar.next.near", size: "S" },
  ],
  gap: 4,
  justify: "center",
};

const make = (id: string, title: string, about: string, rule: object, also?: string): Ready => ({
  rule: { id: `ready-${id}`, title, ...rule } as unknown as IslandRule,
  about,
  ...(also && { also: `ready-${also}` }),
});

/** In the order they are offered: what most people want first. */
export const READY: readonly Ready[] = [
  make("music", "Music", "The title, and opened its cover, who plays it, a bar and keys", {
    when: "media.playing",
    show: "{media.title}",
    icon: "music",
    open: music,
  }),
  make("timer", "Timer", "The time that is left, and opened its keys", {
    when: timerIs(["running", "paused"]),
    show: "{timer.left}",
    icon: "timer",
    open: timer,
  }),
  make("timer-done", "Time is up", "Until you tap it, for ten minutes at most", {
    when: timerIs("done"),
    show: "Time's up",
    icon: "bell",
    tap: { do: "timer.stop" },
  }),
  make(
    "countdown",
    "Countdown",
    "The name of the next countdown on this screen and the time left. It also says when it is over",
    {
      when: "countdown.next",
      show: "{countdown.next} · {countdown.next.at:until}",
      icon: "clock",
      open: countdown,
    },
    "countdown-over",
  ),
  make("countdown-over", "Countdown is over", "Its name, once, for half a minute", {
    when: "countdown.over",
    show: "{countdown.over}: it's here",
    icon: "bell",
  }),
  make("friend-game", "A friend begins a game", "Their name on Steam and the game, for a moment", {
    when: "steam.friend.game",
    show: "{steam.friend} plays {steam.friend.game}",
    icon: "game",
  }),
  make("friend", "A friend comes online", "Their name on Steam, for a moment", {
    when: { all: ["steam.friend", "!steam.friend.game"] },
    show: "{steam.friend} is online",
    icon: "users",
  }),
  make("on-air", "On air", "That OBS or Meld Studio streams or records, and opened since when", {
    when: { value: "onair.auto.state", is: ["live", "recording"] },
    show: "{onair.auto.state}",
    icon: "record",
    open: onAir,
  }),
  make("appointment", "An appointment is near", "Its title, which can be read there, and how long until it begins", {
    when: { value: "calendar.next.near", above: 0 },
    show: "{calendar.next} · {calendar.next.at:until}",
    icon: "calendar",
    open: appointment,
  }),
  make("agents-wait", "Coding agents that wait", "How many need you, and opened the names of their projects", {
    when: { value: "agents.waiting", above: 0 },
    show: "Waiting for you: {agents.waiting}",
    icon: "robot",
    open: sessions("waiting"),
  }),
  make("agents-done", "A coding agent is done", "The name of its project, for a moment, and opened all that are done", {
    when: "agents.done",
    show: "{agents.done} is done",
    icon: "check",
    open: sessions("done"),
  }),
  make("back", "A source is back", "Its name, for 4 seconds", {
    when: { value: "source.returns", changes: true },
    seconds: 4,
    show: "{source.back} is back",
    icon: "refresh",
  }),
  make("muted", "Muted in Wave Link", "The name of the channel or mix, for a moment", {
    when: "wavelink.muted",
    show: "{wavelink.muted} is muted",
    icon: "mute",
  }),
];

/** Those that are over in a moment come first, or what lasts would hide them. A countdown can last for months. */
export const RANKS: readonly string[] = [
  ...["muted", "back", "friend-game", "friend", "timer-done", "countdown-over", "agents-done", "agents-wait"],
  ...["appointment", "timer", "on-air", "music", "countdown"],
].map((id) => `ready-${id}`);
