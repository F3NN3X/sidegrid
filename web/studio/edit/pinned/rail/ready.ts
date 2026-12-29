// Ready-made things for a rail: what most people have on theirs. Each is only a start, and can be changed as any other. Pure.
import { safe } from "../../../../engine/values/names.ts";
import type { Actions, RailItem, RailKey, RailWidget, Screen } from "../../../../formats/types.ts";

/** A row of a list, as something to choose. */
interface Row {
  value: string;
  title: string;
}

interface About {
  screen: Screen;
  /** The page that is shown. */
  page: string;
  /** The microphones there are now. */
  inputs: readonly Row[];
  /** All screens of the user's that are as large as this one, by their names. */
  screens: readonly Row[];
}

export interface Ready {
  title: string;
  item: RailItem;
}

const key = (id: string, title: string, icon: RailKey["icon"], tap: Actions, badge?: RailKey["badge"]): RailKey => ({
  id,
  title,
  icon,
  tap,
  ...(badge !== undefined && { badge }),
});

/** A key's name can have values in braces. The title of a screen has none, also when there are braces in it. */
const noBraces = (title: string) => title.replaceAll("{", "(").replaceAll("}", ")");

/** Windows' own name for a microphone has braces in it, which in an action are for values. So it is said which row it is. */
function mute({ value }: Row, name: string): RailKey {
  const row = `audio.channels.${safe(value)}`;
  const tap = { do: "audio.mute", with: { channel: `{${row}.id}` } };
  return key("mic", name, "mic", tap, `${row}.muted`);
}

const AGENTS = "sidegrid/agents";
/** As many keys as a key can open. */
const MOST_KEYS = 24;

export const newKey = (page: string): RailKey => key("key", "Button", "star", { page });
const muteAlerts = key("mute-alerts", "Mute alerts", "bell", { do: "screen.mute" }, "screen.muted");
const lock = key("lock", "Lock", "lock", { do: "screen.lock" }, "screen.locked");
/** What a rail with keys of one's own begins with, beside one to change: what works without anything connected. */
export const ownKeys: readonly RailKey[] = [muteAlerts, lock];
export const clock: RailWidget = { id: "rail-clock", widget: "sidegrid/clock", settings: { face: "narrow" } };

export function readyFor({ screen, page, inputs, screens }: About): Ready[] {
  // Where they are answered, when there is such a page.
  const agents = screen.pages.find(({ cards }) => cards.some(({ widget, off }) => widget === AGENTS && !off));
  const mics =
    inputs.length === 0
      ? [
          // Which one is chosen once there is one.
          {
            title: "Mute the microphone",
            item: key("mic", "Microphone", "mic", { do: "audio.mute", with: { channel: "" } }),
          },
        ]
      : inputs.map((row) => ({
          title: inputs.length === 1 ? "Mute the microphone" : `Mute ${row.title}`,
          item: mute(row, inputs.length === 1 ? "Microphone" : noBraces(row.title)),
        }));
  const [first, ...others] = screens.slice(0, MOST_KEYS).map(({ value, title }) => ({
    title: noBraces(title),
    tap: { screen: value },
  }));
  return [
    ...mics,
    {
      title: "Mute in Discord",
      item: key("discord-mute", "Discord", "headset", { do: "discord.mute" }, "discord.muted"),
    },
    { title: "Mute alerts", item: muteAlerts },
    { title: "Lock the page", item: lock },
    {
      title: "Windows sound settings",
      item: key("sound-settings", "Sound", "volume", { do: "audio.settings" }),
    },
    { title: "Clock", item: clock },
    {
      title: "Waiting agents",
      item: key("agents-wait", "Agents", "robot", { page: agents?.id ?? page }, "agents.waiting"),
    },
    { title: "Live, from OBS", item: key("live", "Live", "record", { do: "obs.stream" }, "obs.streaming") },
    {
      title: "Live, from Meld Studio",
      item: key("live-meld", "Live", "record", { do: "meld.stream" }, "meld.streaming"),
    },
    ...(first && others.length > 0
      ? [{ title: "Screens", item: key("screens", "Screens", "monitor", { keys: [first, ...others] }) }]
      : []),
  ];
}
