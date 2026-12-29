// Made-up values for everything that is declared: what a value usually is, when there is trouble, when nobody knows it, when it is long, and
// at its largest. The same each time, so two pictures can be laid beside each other.
import levels from "../../builtin/levels.json";
import { within } from "../engine/values/names";
import type { Source as SourceFile, Value, WireHistory, WireValue } from "../formats/types";
import { CAMERA, isCamera, scene } from "./scenes";

export const SAMPLES = ["usual", "trouble", "missing", "long", "largest"] as const;
export type Sample = (typeof SAMPLES)[number];

/** When it is on all pictures: a Wednesday evening. */
export const NOW = new Date(2026, 8, 30, 21, 48, 7).getTime();
/** The made-up places are in the zone of who draws them, as the times are. */
const HERE = Intl.DateTimeFormat().resolvedOptions().timeZone;
const MINUTE = 60_000;

/** A date somebody has chosen, for a setting that starts without one. */
export const CHOSEN = "2026-10-13T09:30";
/** And rows of a list, by the names every made-up list has. */
export const CHOSEN_ROWS = ["sidegrid-1", "sidegrid-2", "sidegrid-3"];

/** What a number with this unit often is, and about the most it can be. */
const NUMBERS: Record<string, [usual: number, largest: number]> = {
  "%": [42, 100],
  "°C": [58, 105],
  W: [88, 1250],
  Hz: [4.65e9, 5.95e9],
  rpm: [1240, 12_800],
  bpm: [76, 150],
  iB: [2.1e10, 9.9e14],
  B: [4.12e11, 9.9e14],
  "B/s": [6.4e6, 9.9e9],
  "bit/s": [6.1e6, 9.9e9],
  fps: [118, 999],
  ms: [8.4, 999],
  s: [5460, 863_000],
  dB: [-18.4, -60.2],
  m: [1.8, 98_500],
  g: [640, 125_000],
  Wh: [3840, 9.9e6],
  ppm: [620, 5000],
  lx: [320, 99_999],
  hPa: [1013, 1048],
  V: [1.18, 1.52],
};
/** Values that are nothing like others with their unit. */
const OWN: Record<string, [usual: number, largest: number]> = {
  "display.hz": [144, 360],
  "net.use": [0.6, 100],
  "net.adapters.use": [0.6, 100],
  "net.cards.speed": [1e9, 1e10],
  "energy.today": [1240, 48_000],
  "energy.yesterday": [3180, 48_000],
  "energy.month": [68_400, 1.4e6],
  "energy.today.cost": [0.37, 9999],
  "energy.yesterday.cost": [0.95, 9999],
  "energy.month.cost": [20.52, 99_999],
  "energy.today.time": [21_600, 86_400],
  "energy.yesterday.time": [43_200, 86_400],
  "energy.month.time": [1.05e6, 2.67e6],
  "internet.lost": [0.4, 100],
  "ping.lost": [1.2, 100],
  "drives.read-total": [2.6e13, 9.9e14],
  "drives.cycles": [812, 9999],
  "game.fps.mean": [112, 999],
  "game.fps.min": [48, 480],
  "game.fps.max": [143, 999],
  "game.latency": [21.5, 180],
  "heart.lowest": [58, 115],
  "heart.average": [71, 154],
  "heart.highest": [104, 206],
  "audio.silenced": [3, 24],
  "wavelink.silenced": [3, 24],
  "drives.total": [1e12, 9.9e14],
  "drives.hours": [3.1e7, 3.5e8],
  "deck.sidegrid-1.columns": [3.75, 8],
  "deck.sidegrid-1.rows": [2, 4],
  "deck.sidegrid-1.page": [1, 10],
  "deck.sidegrid-1.pages": [3, 10],
  "temps.limit": [95, 105],
  "power.parts.limit": [360, 1500],
  // As many as the percent beside them says.
  "steam.unlocked": [19.2, 999],
  "steam.all": [55.6, 1000],
  "steam.level": [24, 5000],
  "steam.online": [6, 999],
  "steam.playing": [3, 99],
  "steam.total": [48, 2000],
  "discord.count": [4, 25],
  "discord.room.sidegrid-1.count": [4, 25],
  "discord.room.sidegrid-2.count": [0, 25],
  "discord.room.sidegrid-3.count": [2, 25],
  "steam.games": [212, 29_999],
  "steam.recent.sessions": [14, 180],
  // Hours, days and years of play.
  "steam.played": [3.2e5, 3.6e7],
  "steam.lifetime": [6.4e6, 1.8e8],
  "steam.recent.time": [9.1e4, 1.2e6],
  "steam.recent.two": [1.8e4, 6e5],
  "steam.recent.all": [4.1e5, 3.6e7],
  "timer.length": [1500, 360_000],
  "timer.round": [2, 12],
  "agents.waiting": [1, 12],
  "agents.claude.today": [3.4e6, 9.9e8],
  "agents.claude.today-in": [2.1e5, 9.9e7],
  "agents.claude.today-out": [1.6e5, 9.9e7],
  "agents.claude.today-cache": [3.03e6, 7.9e8],
  "agents.claude.week": [2.1e7, 9.9e9],
  "agents.claude.days.tokens": [4.2e6, 9.9e8],
  "agents.codex.today": [8.6e5, 9.9e8],
  "agents.codex.today-in": [1.4e5, 9.9e7],
  "agents.codex.today-out": [6e4, 9.9e7],
  "agents.codex.today-cache": [6.6e5, 7.9e8],
  "agents.codex.week": [6.2e6, 9.9e9],
  "agents.codex.days.tokens": [1.1e6, 9.9e8],
  "agents.sessions.cost": [1.84, 999],
  "twitch.viewers": [128, 99_999],
  "youtube.viewers": [46, 99_999],
  "chat.viewers": [174, 199_998],
  // A mild day, and the coldest there is.
  "weather.temp": [14, -38],
  "weather.feels": [12, -52],
  "weather.low": [6, -41],
  "weather.high": [19, -28],
  "weather.days.low": [7, -41],
  "weather.days.high": [16, -28],
  "weather.hours.temp": [14, -38],
  "weather.wind": [5, 38],
  "weather.gust": [9, 61],
  "weather.wind.from": [225, 360],
  "weather.pressure": [1013, 1048],
  "weather.rain": [1.4, 124],
  "weather.days.rain": [2.4, 124],
  "weather.uv": [3, 14],
  "weather.uv-high": [5, 14],
  "weather.days.uv": [4, 14],
  "weather.hours.uv": [3, 14],
};
/** Times that are not a while ago, by their row. */
const TIMES: Record<string, (i: number) => number> = {
  "weather.hours.time": (i) => new Date(NOW).setMinutes(0, 0, 0) + i * 60 * MINUTE,
  "weather.days.date": (i) => new Date(NOW).setHours(12, 0, 0, 0) + i * 1440 * MINUTE,
  "calendar.date": () => new Date(NOW).setHours(12, 0, 0, 0),
  "calendar.weekdays.at": (i) => new Date(NOW).setHours(12, 0, 0, 0) + (i - 2) * 1440 * MINUTE,
  // The timer that is seen has a while to go, and the game was begun this evening.
  "timer.ends": () => NOW + 17 * MINUTE,
  "steam.started": () => NOW - 102 * MINUTE,
  "calendar.month.now.at": () => new Date(NOW).setHours(12, 0, 0, 0) - 29 * 1440 * MINUTE,
  "weather.sunrise": () => new Date(NOW).setHours(7, 12, 0, 0),
  "weather.sunset": () => new Date(NOW).setHours(18, 55, 0, 0),
};
/** What a widget has open before anybody touches it. */
const OPENED = [
  ["calendar.month.", "now"],
  ["spotify.lists.", "all"],
  ["spotify.songs.", "liked"],
];
/** What stands for any name is one of these. */
const namedOf = (name: string) => {
  // Several channels are chosen at once.
  const all = name.startsWith("discord.room.") ? CHOSEN_ROWS : ["sidegrid-1"];
  const first = OPENED.find(([front]) => name.startsWith(front));
  return (first ? [first[1]] : all).map((one) => name.replace("*", one));
};
/** Lists that are always this long. */
const ROWS: Record<string, number> = { "calendar.weekdays": 7, "weather.days": 7 };
/** Lists of many small things. */
const MANY: Record<string, [number, number]> = {
  "cpu.cores": [16, 64],
  "cpu.sidegrid-1.cores": [16, 64],
  cpus: [1, 2],
  gpus: [2, 3],
  "weather.hours": [48, 48],
  "agents.claude.limits": [2, 3],
  "wavelink.channels": [5, 8],
  "wavelink.mixes": [2, 5],
  "wavelink.inputs": [2, 4],
  "audio.inputs": [2, 5],
  "audio.channels": [6, 16],
  "audio.outputs": [3, 6],
  "audio.devices": [4, 10],
  "agents.claude.days": [35, 35],
  "agents.codex.limits": [2, 3],
  "agents.codex.days": [35, 35],
  "agents.limits": [4, 6],
  "agents.sessions": [4, 12],
  "agents.claude.models": [3, 8],
  "agents.codex.models": [2, 8],
  "deck.sidegrid-1.keys": [6, 32],
};
/** What a program has no words for: a picture with it is without them too. */
const UNSAID = ["bitrate", "fps", "dropped", "level", "paused", "buffer"].map((what) => `onair.meld.${what}`);
/** What some fields of a list hold. */
const WORDS: Record<string, string[]> = {
  name: ["Example", "Harbour", "Lantern", "Meadow", "Pebble", "Quarry", "Ripple", "Summit", "Thicket", "Willow"],
  icon: ["mouse", "keyboard", "headset", "game", "mic", "phone", "battery"],
  ip4: ["192.0.2.14", "192.0.2.131"],
  ip6: ["2001:db8::14", "2001:db8::a3"],
  front: ["Harbour Editor"],
  text: ["Good evening", "That was close", "What is this song?", "See you tomorrow, and thanks for the stream"],
};
/** Lists whose names are nothing like others. */
const NAMES: Record<string, string[]> = { "calendar.weekdays": ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] };
/** The ids of rows that a widget names from the start. */
const IDS: Record<string, string[]> = { services: ["sensor-api"] };
/** What kind each row of a list is: the same ones are in the list of those that are measured. */
const KINDS = ["output", "input", "output", "input", "app"];
/** How the frame times of a game are spread: most are quick, and a few are not. */
const SPREAD = [
  [6, 4],
  [7, 21],
  [8, 34],
  [9, 18],
  [10, 12],
  [12, 5],
  [14, 2.5],
  [16, 1.4],
  [18, 1],
  [20, 0.6],
  [25, 0.3],
  [35, 0.2],
];
/** All the bars it can have, as a game with every kind of frame would. */
const WHOLE_SPREAD = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 18, 20, 25, 35, 50, 100].map((from, i) => [
  from,
  1 + 17 * Math.exp(-((i - 7) ** 2) / 8),
]);
const LONG = "Example with a name that is longer than most of them ever are";
/** The long ones that people really have. */
const LONGEST: Record<string, string[]> = {
  "energy.currency": ["złoty"],
  "cpu.name": ["AMD Ryzen 9 9950X3D 16-Core Processor"],
  "gpu.name": ["NVIDIA GeForce RTX 4070 Ti SUPER"],
  "cpus.name": ["Intel(R) Core(TM) Ultra 9 285K Processor"],
  "gpus.name": ["NVIDIA GeForce RTX 4070 Ti SUPER"],
  "net.cards.ip4": ["203.0.113.254"],
  "net.cards.ip6": ["2001:db8:85a3:8d3:1319:8a2e:370:7348"],
  "net.name": ["Intel(R) Ethernet Controller I226-V"],
  "display.size": ["7680 x 2160"],
  "calendar.month": ["September 2026"],
  "drives.name": ["Samsung SSD 990 PRO with Heatsink 4TB", "Seagate IronWolf Pro ST20000NT001", "Backup"],
  "batteries.name": ["Logitech G PRO X SUPERLIGHT 2 DEX", "Xbox Elite Wireless Controller Series 2"],
  "weather.place": ["Santa Cruz de Tenerife"],
  "weather.text": ["Thunderstorm with hail"],
  "weather.zone": [HERE],
  "net.cards.description": ["Intel(R) Ethernet Controller I226-V", "MediaTek Wi-Fi 7 MT7927 Wireless LAN Card"],
  "game.api": ["Direct3D 12"],
  "game.resolution": ["7680x2160"],
  "drives.format": ["exFAT"],
  "steam.status": ["Playing now"],
  "steam.session": ["123:45"],
  "steam.average": ["12:45"],
  "steam.name": ["The Lantern Keeper of the Harbour"],
  "steam.game": ["Harbour Lights: The Lantern Keeper's Tale - Definitive Edition"],
  "steam.latest": ["Keeper of the Northern Lighthouse"],
  "steam.recent.name": [
    "Harbour Lights: The Lantern Keeper's Tale - Definitive Edition",
    "Tin Rockets 2: Beyond the Paper Moon - Game of the Year Edition",
    "Meadow Keeper Simulator 2026: Complete Collection",
    "Low Orbit: The Long Way Home (Early Access)",
    "The Long Winter of the Northern Lighthouse",
  ],
  "steam.friends.name": [
    "The Lantern Keeper of the Harbour",
    "xX_TinRocketPilot_from_Orbit_Xx",
    "Marlow (away until next Monday)",
    "Juniper and the Seven Mountains",
    "Old Lantern at the End of a Pier",
  ],
  "steam.friends.game": ["Harbour Lights: The Lantern Keeper's Tale - Definitive Edition"],
  "steam.friends.seen": ["11 months ago"],
  "agents.sessions.agent": ["Claude Code", "Codex"],
  "agents.done": ["harbour-lights-of-the-north"],
  "agents.sessions.name": ["harbour-lights-of-the-north", "the-long-winter-website", "lantern", "paper-moon-two"],
  "agents.sessions.model": ["large, with a long memory"],
  "agents.sessions.tool": ["NotebookEdit"],
  "agents.limits.agent": ["Claude Code", "Claude Code", "Codex", "Codex"],
  "agents.limits.name": ["5 hours", "Week, all models", "5 hours", "Week"],
  "alerts.name": ["The Lantern Keeper's Messages", "Drive D is almost full", "Harbour Mail"],
  "alerts.history.name": ["The Lantern Keeper's Messages", "Drive D is almost full", "Harbour Mail"],
  "steam.news.game": ["Harbour Lights: The Lantern Keeper's Tale - Definitive Edition"],
  "steam.news.date": ["Nov 30"],
  "scenes.list.name": ["Everything ready for the evening stream"],
  "scenes.list.text": ["Step 12 of 20: OBS Studio isn't connected. Check its address and password."],
};

/** Texts that are nothing like others, by the whole name of their value. */
const TEXTS: Record<string, string[]> = {
  "news.list.title": [
    "The harbour opens again after a long winter",
    "Old lighthouse finds a new keeper",
    "Ferries sail every hour from Monday",
    "Three boats, one bridge and a very patient swan",
    "Fair weather until the weekend",
  ],
  "news.list.source": ["Harbour Post", "The Lantern", "Island Weekly"],
  "news.list.text": [
    "The first boats went out this morning, two weeks earlier than last year. The café on the pier is open too.",
  ],
  "news.feeds.name": ["Harbour Post", "The Lantern", "Island Weekly"],
  "energy.currency": ["€"],
  "weather.place": ["Lakeside"],
  "weather.text": ["Clear"],
  "weather.zone": [HERE],
  "net.cards.description": ["2.5 Gigabit Ethernet", "Wi-Fi 7 card"],
  "game.api": ["Vulkan"],
  "game.resolution": ["2560x1440"],
  "drives.format": ["NTFS"],
  "steam.status": ["Playing now"],
  "steam.session": ["01:42"],
  "steam.average": ["01:15"],
  "steam.game": ["Harbour Lights"],
  "steam.most": ["Harbour Lights"],
  "steam.latest": ["First light"],
  "steam.recent.name": ["Harbour Lights", "Tin Rockets", "Meadow Keeper", "Low Orbit", "The Long Winter"],
  "steam.friends.name": ["Pebble", "Marlow", "tinyfox", "Juniper", "Old Lantern"],
  "steam.friends.game": ["Tin Rockets", "Harbour Lights", "Low Orbit"],
  "steam.friends.seen": ["3 hours ago", "2 days ago"],
  "steam.news.title": [
    "Update 1.4: new islands to find",
    "The winter event has begun",
    "Patch notes for this week",
    "A look at what comes next year",
    "Now with controller support",
  ],
  "steam.news.game": ["Tin Rockets", "Harbour Lights", "Low Orbit"],
  "steam.news.date": ["Dec 18", "Dec 12", "Nov 30"],
  "discord.channel": ["Harbour bar"],
  "discord.server": ["Lantern club"],
  "spotify.title": ["Paper Boats on the River"],
  "spotify.artist": ["Low Tide, The Harbour Lights"],
  "spotify.album": ["Harbour Lights"],
  "spotify.device": ["Living room"],
  "spotify.says": ["Spotify wants a break until 14:20."],
  "spotify.told": ["Added to Liked Songs"],
  "spotify.no-queue": ["Spotify wants a break until 14:20."],
  "spotify.no-devices": ["Spotify wants a break until 14:20."],
  "spotify.devices.name": ["Living room", "This PC", "Phone"],
  "spotify.lists.all.rows.title": ["Rainy evening", "Long drive", "Kitchen", "Focus", "Old favourites"],
  "spotify.lists.all.place": ["1–20 of 48"],
  "spotify.lists.all.says": ["Spotify wants a break until 14:20."],
  "spotify.songs.liked.title": ["Liked Songs"],
  "spotify.songs.liked.rows.title": ["Tin Rockets", "Meadow Keeper", "Low Orbit"],
  "spotify.songs.liked.rows.artist": ["Low Tide", "Old Lantern", "The Harbour Lights"],
  "spotify.songs.liked.place": ["1–20 of 212"],
  "spotify.songs.liked.says": ["Spotify wants a break until 14:20."],
  "spotify.queue.title": ["Tin Rockets", "Meadow Keeper", "Low Orbit"],
  "spotify.queue.artist": ["Low Tide", "Old Lantern", "The Harbour Lights"],
  "discord.room.sidegrid-1.name": ["Harbour bar"],
  "discord.room.sidegrid-2.name": ["Quiet corner"],
  "discord.room.sidegrid-3.name": ["Game night"],
  ...Object.fromEntries(CHOSEN_ROWS.map((one) => [`discord.room.${one}.server`, ["Lantern club"]])),
  "calendar.next": ["Team lunch"],
  "calendar.month": ["September 2026"],
  "scenes.list.name": ["Start streaming", "Good night", "Film"],
  "streamerbot.actions.name": ["Wave hello", "Start the quiz", "Thank the raid"],
  "streamerbot.actions.group": ["Chat"],
  "scenes.list.text": ["Step 2 of 5"],
  "agents.sessions.agent": ["Claude Code", "Codex"],
  "agents.done": ["harbour"],
  "agents.sessions.name": ["harbour", "lantern", "tin-rockets", "meadow"],
  "agents.sessions.model": ["large", "small"],
  "agents.sessions.tool": ["Edit", "Bash", "Read"],
  "agents.limits.agent": ["Claude Code", "Claude Code", "Codex", "Codex", "Codex", "Codex"],
  "agents.limits.name": ["5 hours", "Week", "5 hours", "Week", "Month", "Year"],
  "agents.claude.models.name": ["large", "medium", "small"],
  "agents.codex.models.name": ["large", "small"],
  "agents.claude.projects.name": ["harbour", "lantern", "meadow"],
  "agents.codex.projects.name": ["tin-rockets", "harbour"],
  "alerts.name": ["Lantern Mail", "Drive D is almost full", "Harbour Chat", "Graphics card is hot"],
  "alerts.text": [
    "Your order is on its way",
    "18 GB of 2 TB is free",
    "Marlow: are you coming tonight?",
    "84 °C for five minutes",
  ],
  "alerts.history.name": ["Lantern Mail", "Drive D is almost full", "Harbour Chat", "Graphics card is hot"],
  "alerts.history.text": [
    "Your order is on its way",
    "18 GB of 2 TB is free",
    "Marlow: are you coming tonight?",
    "84 °C for five minutes",
  ],
};
/** Who is in a game, who is there and who was there, as a list of friends has them. */
const FRIENDS = ["In game", "Online", "Away", "Offline", "Busy"];
/** What a word is where the pictures have to show each of them. */
const STANDS: Record<string, Partial<Record<Sample, string>>> = {
  "internet.state": { usual: "ok", trouble: "provider-gone", largest: "router-gone" },
  "onair.auto.program": { usual: "obs", trouble: "obs", long: "obs", largest: "obs" },
  "onair.obs.program": { usual: "obs", trouble: "obs", long: "obs", largest: "obs" },
  "onair.meld.program": { usual: "meld", trouble: "meld", long: "meld", largest: "meld" },
  "spotify.repeat": { usual: "off", trouble: "one", long: "all", largest: "all" },
  "timer.state": { usual: "running", trouble: "done", long: "paused", largest: "off" },
  "net.kind": { usual: "cable", trouble: "none", long: "wifi", largest: "wifi" },
  "weather.wind.point": { usual: "sw", trouble: "nw", long: "ne", largest: "n" },
};

const HOUR = 60 * MINUTE;
/** Hours from the start of today, how many it lasts, and what it is: one for whole days that began yesterday, one over midnight, and two at once. */
const EVENTS: [at: number, hours: number, title: string, place: string][] = [
  [-24, 72, "Harbour festival", ""],
  [20.5, 4, "Night train", "Platform 3"],
  [21.5, 1, "Phone call", ""],
  [23, 0.5, "Water the plants", "Balcony"],
  [32, 1, "Breakfast", "Corner cafe"],
  [34, 1.5, "Planning", "Room 2"],
  [34.5, 1, "Interview", "Room 5"],
  [48, 48, "Cabin trip", "By the lake"],
];
const eventsOf = (sample: Sample) => {
  const midnight = new Date(NOW).setHours(0, 0, 0, 0);
  const count = sample === "largest" ? 24 : EVENTS.length;
  return Array.from({ length: count }, (_, i) => {
    const [at, hours, title, place] = EVENTS[i % EVENTS.length];
    const start = midnight + (at + 72 * Math.floor(i / EVENTS.length)) * HOUR;
    const isLong = sample === "long";
    const day = Math.max(new Date(start).setHours(0, 0, 0, 0), midnight);
    const last = start + (hours - 24) * HOUR;
    return {
      id: `sidegrid-${i + 1}`,
      title: isLong ? `${LONG} ${i + 1}` : title,
      place: sample === "missing" ? null : isLong ? LONG : place,
      start,
      end: start + hours * HOUR,
      day,
      last: hours >= 24 && last > day ? last : null,
      allday: hours % 24 === 0,
      state: start <= NOW ? "on" : "ok",
    };
  });
};
/** The days of the month that have an appointment. */
const BUSY = [3, 8, 9, 14, 17, 22, 24, 29, 30];
/** The month that is on the pictures, and the longest one there is with the most empty places before it. */
const daysOf = (sample: Sample) => {
  const [before, days] = sample === "largest" ? [6, 31] : [1, 30];
  const empty = Array.from({ length: before }, (_, i) => ({ id: `before-${i + 1}` }));
  const all = Array.from({ length: days }, (_, i) => ({
    id: `day-${i + 1}`,
    n: i + 1,
    state: i === 29 ? "on" : "off",
    "this-week": i >= 27,
  }));
  return [...empty, ...all];
};
/** The same as a card has them that pages through the months. */
const monthOf = (sample: Sample) =>
  daysOf(sample).map((day: { id: string; n?: number }) =>
    day.n !== undefined
      ? {
          ...day,
          at: new Date(NOW).setHours(12, 0, 0, 0) + (day.n - 30) * 1440 * MINUTE,
          events: sample === "missing" ? null : sample === "largest" || BUSY.includes(day.n),
        }
      : day,
  );
const GAMES = [
  "Harbour Lights",
  "Tin Rockets",
  "Meadow Keeper",
  "Low Orbit",
  "The Long Winter",
  "Paper Moon",
  "Old Lantern",
];
const SHOPS = ["steam", "steam", "epic", "xbox", "steam", "own"];
/** A few games, and as many as somebody has. Not every shop keeps a cover or says how long one was played, and one of them runs. */
const gamesOf = (sample: Sample) =>
  Array.from({ length: sample === "largest" ? 200 : 14 }, (_, i) => {
    const shop = SHOPS[i % SHOPS.length];
    const isSteam = shop === "steam" && sample !== "missing";
    const again = i < GAMES.length ? "" : ` ${Math.floor(i / GAMES.length) + 1}`;
    return {
      id: `sidegrid-${i + 1}`,
      name: sample === "long" ? `${LONG} ${i + 1}` : `${GAMES[i % GAMES.length]}${again}`,
      shop,
      // Nobody sees more than these without scrolling.
      cover: isSteam && i % 8 !== 4 && i < 40 ? `poster-${i}` : null,
      wide: isSteam ? `banner-${i}` : null,
      color: ["#31617a", "#78553f", "#4c6b36", "#6b3a63"][i % 4],
      played: isSteam ? NOW - (i * 31 + 2) * HOUR : null,
      time: isSteam ? (sample === "largest" ? 9999 : 412 - i * 23) * 3600 : null,
      size: shop === "own" || sample === "missing" ? null : (4 + ((i * 37) % 90)) * 1e9,
      running: i === 0,
    };
  });
/** Each reading is of one kind, and has the number of that. */
const READ: readonly [name: string, kind: "temp" | "fan" | "power", usual: number, largest: number][] = [
  ["Processor", "temp", 62, 105],
  ["Graphics card", "temp", 58, 104],
  ["Graphics card hot spot", "temp", 69, 110],
  ["Mainboard", "temp", 38, 100],
  ["Drive C", "temp", 44, 100],
  ["Processor fan", "fan", 1240, 12_800],
  ["Case fan", "fan", 820, 12_800],
  ["Pump", "fan", 2650, 12_800],
  ["Processor package", "power", 88, 1250],
  ["Graphics card board", "power", 214, 1250],
];
const sensorsOf = (sample: Sample) =>
  Array.from({ length: sample === "largest" ? 40 : READ.length }, (_, i) => {
    const [name, kind, usual, largest] = READ[i % READ.length];
    const isAgain = i >= READ.length;
    return {
      id: `sidegrid-${i + 1}`,
      name: sample === "long" ? `${LONG} ${i + 1}` : isAgain ? `${name} ${i + 1}` : name,
      kind,
      [kind]: sample === "missing" ? null : sample === "largest" ? largest : usual,
    };
  });
/** Every channel in every mix, as the lists of those are made up. */
const sendsOf = (sample: Sample) => {
  const [channels, mixes] = sample === "largest" ? [8, 5] : [5, 2];
  return Array.from({ length: channels * mixes }, (_, i) => {
    const [mix, channel] = [Math.floor(i / channels) + 1, (i % channels) + 1];
    const level = sample === "largest" ? 100 : [80, 35, 0, 100, 60][(i + mix) % 5];
    const name = CHANNELS[(channel - 1) % CHANNELS.length];
    return {
      id: `sidegrid-${mix}/sidegrid-${channel}`,
      channel: `sidegrid-${channel}`,
      mix: `sidegrid-${mix}`,
      name: sample === "long" ? `${LONG} ${channel}` : channel > CHANNELS.length ? `${name} ${channel}` : name,
      in: `Mix ${mix}`,
      level: sample === "missing" ? null : level,
      db: sample === "missing" || level === 0 ? null : Math.round(-1710 * (1 - (level / 100) ** 0.22)) / 10,
      muted: sample === "missing" ? null : channel === 3,
    };
  });
};
const PEOPLE = ["Pebble", "Marlow", "tinyfox", "Juniper"];
/** Who is in a call: one talks, one is the user, one is muted and one hears nothing. */
const peopleOf = (sample: Sample) =>
  Array.from({ length: sample === "largest" ? 25 : PEOPLE.length }, (_, i) => ({
    id: `sidegrid-${i + 1}`,
    name:
      sample === "long" ? `${LONG} ${i + 1}` : `${PEOPLE[i % PEOPLE.length]}${i < PEOPLE.length ? "" : ` ${i + 1}`}`,
    talks: i === 0,
    me: i === 1,
    muted: i % 4 > 1,
    deafened: i % 4 === 3,
  }));
/** What is off on these pictures. Every other switch is on, on all of them. */
const OFF: Record<string, readonly Sample[]> = {
  "discord.hidden": ["usual", "long", "largest"],
  "discord.muted": ["usual", "largest"],
  "discord.room.sidegrid-2.here": ["usual", "long", "largest"],
  "discord.room.sidegrid-3.here": ["usual", "long", "largest"],
  "discord.deafened": ["usual", "long", "largest"],
  "spotify.explicit": ["usual"],
  // A song on most of them, and an episode on one.
  "spotify.episode": ["usual", "long", "trouble"],
  "spotify.shuffle": ["usual"],
  "spotify.liked": ["usual", "largest"],
};
/** Texts that are there only now and then: on these pictures. */
const SOMETIMES: Record<string, readonly Sample[]> = {
  "spotify.says": ["trouble"],
  "spotify.told": ["long"],
  "spotify.lists.all.says": ["trouble"],
  "spotify.songs.liked.says": ["trouble"],
  "spotify.no-queue": ["trouble"],
  "spotify.no-devices": ["trouble"],
};
/** The same in a chosen channel, where nobody can say who talks. */
const roomOf = (count: number) => (sample: Sample) =>
  peopleOf(sample)
    .slice(0, sample === "largest" ? undefined : count)
    .map(({ talks: _, ...one }) => one);
const CHANNELS = ["Game", "Music", "Browser", "Voice chat", "System"];
/** Lists that only make sense as a whole. */
const WHOLE: Record<string, (sample: Sample) => unknown[]> = {
  "internet.parts": (sample) =>
    ["This PC", "Router", "Provider", "Internet"].map((name, i) => {
      const isGone = sample === "trouble" && i > 1;
      const ms = sample === "largest" ? 999 : [0, 1.4, 6.8, 12.6][i];
      const lost = sample === "largest" ? 100 : sample === "long" ? 6.7 : 0;
      const isAsked = i > 0 && !isGone && sample !== "missing";
      return {
        id: `sidegrid-${i + 1}`,
        name,
        state: isGone ? "gone" : sample === "missing" && i > 0 ? "silent" : "ok",
        ms: isAsked ? ms : null,
        lost: isAsked ? lost : null,
      };
    }),
  games: gamesOf,
  "calendar.events": eventsOf,
  "calendar.days": daysOf,
  "calendar.month.now.days": monthOf,
  "pc.sensors": sensorsOf,
  "discord.people": peopleOf,
  "discord.room.sidegrid-1.people": roomOf(4),
  "discord.room.sidegrid-2.people": roomOf(0),
  "discord.room.sidegrid-3.people": roomOf(2),
  "wavelink.sends": sendsOf,
};

/** The last word of each name that a symbol is named by: what stands there is an icon. */
export const symbols = new Set(["icon"]);

type Known = Record<string, Value>;

function numberOf(name: string, value: Value, sample: Sample, known: Known, i: number): number {
  const top =
    typeof value.max === "string" && known[value.max]
      ? numberOf(value.max, known[value.max], sample, known, 0)
      : value.max;
  // Not one of the numbers that differ: the week that the made-up day, 30 September 2026, is in.
  if (name === "calendar.week" && sample !== "largest") return 40;
  const [usual, largest] = OWN[name] ?? NUMBERS[value.unit ?? ""] ?? [37, 99_999];
  const isTop = typeof top === "number";
  if (sample === "largest") return isTop ? top : largest;
  const bounds = typeof value.levels === "string" ? levels[value.levels] : value.levels;
  if (sample === "trouble" && bounds?.danger !== undefined) {
    const isShare = value.levels === "load" || value.levels === "full";
    return isShare && isTop
      ? (top * (bounds.danger + 1)) / 100
      : bounds.danger + ("low" in bounds && bounds.low ? -1 : 1);
  }
  // Rows differ, and so do values of the same kind.
  const share = 0.75 + ((name.length * 7 + i * 13) % 10) / 20;
  return isTop && value.unit !== "°C" ? top * 0.42 * share : usual * share;
}

function wordOf({ states = {}, map = {} }: Value, sample: Sample, i: number): string {
  const all = [...new Set([...Object.keys(states), ...Object.keys(map)])];
  const bad = all.find((word) => states[word] === "danger") ?? all.find((word) => states[word] === "warning");
  const longest = [...all].sort((a, b) => (map[b] ?? b).length - (map[a] ?? a).length)[0];
  if (sample === "trouble" && bad && i % 3 === 0) return bad;
  if (sample === "long" || sample === "largest") return longest ?? "word";
  return all[i % Math.max(all.length, 1)] ?? "word";
}

function textOf(name: string, sample: Sample, i: number): string {
  if (symbols.has(name.split(".").at(-1) ?? "")) return WORDS.icon[i % WORDS.icon.length];
  const longest = LONGEST[name];
  const own = TEXTS[name];
  // What names a row is another text in each.
  const isAgain = i >= (own?.length ?? 0) && /\.(name|title)$/.test(name);
  if (own && sample !== "long") return `${own[i % own.length]}${isAgain ? ` ${i + 1}` : ""}`;
  if (sample === "long") return longest?.[i % longest.length] ?? (i > 0 ? `${LONG} ${i + 1}` : LONG);
  const field = name.split(".").at(-1) ?? "";
  if (field === "ip4" || field === "ip6") return WORDS[field][i % WORDS[field].length];
  const words = WORDS[field] ?? ["Example"];
  return `${words[i % words.length]} ${i < words.length ? (name.length % 9) + 1 : i}`;
}

function rowsOf(name: string, value: Value, sample: Sample, known: Known): unknown[] {
  if (WHOLE[name]) return WHOLE[name](sample);
  if (name.startsWith("game.spread"))
    return (sample === "largest" ? WHOLE_SPREAD : SPREAD).map(([from, share]) => ({
      from,
      share,
      ...(from >= 18 && { state: from >= 35 ? "danger" : "warning" }),
    }));
  const [usual, most] = MANY[name] ?? [ROWS[name] ?? 5, ROWS[name] ?? 24];
  const count = sample === "largest" ? most : usual;
  return Array.from({ length: count }, (_, i) => {
    const named = (field: string) =>
      OWN[`${name}.${field}`] || TIMES[`${name}.${field}`] ? `${name}.${field}` : field;
    // The end of a scale can be another field of the same row.
    const topOf = ({ max }: Value) => {
      const field = typeof max === "string" && max.startsWith("item.") ? max.slice(5) : "";
      const top = value.fields?.[field];
      return top ? numberOf(named(field), top, sample, known, i) : max;
    };
    const fields = Object.entries(value.fields ?? {}).map(([field, one]) => {
      // Of a row that is there, somebody knows the name.
      const isName = field === (value.key ?? "id") || field === "name";
      const own = `${name}.${field}`;
      if (name === "steam.friends" && field === "state" && sample !== "missing")
        return [field, FRIENDS[i % FRIENDS.length]];
      if (TEXTS[own] && (isName || sample !== "missing")) return [field, textOf(own, sample, i)];
      if (sample === "long" && LONGEST[own]) return [field, textOf(own, sample, i)];
      if (field === "name" && NAMES[name]) return [field, NAMES[name][i]];
      if (field === "id" && IDS[name]?.[i]) return [field, IDS[name][i]];
      if (field === "kind" && name.startsWith("audio.")) return [field, KINDS[Math.min(i, KINDS.length - 1)]];
      // Most of what can be heard is.
      if (field === "muted" && sample !== "missing") return [field, i % 4 === 2];
      if (field === "mention" && sample !== "missing") return [field, i % 4 === 1];
      return [
        field,
        sampled(named(field), { ...one, max: topOf(one) }, isName && sample === "missing" ? "usual" : sample, known, i),
      ];
    });
    const row = Object.fromEntries(fields);
    // Only the first of them is full before it begins again.
    if ("runs-out" in row && sample !== "missing") row["runs-out"] = i === 0 ? NOW + 41 * MINUTE : null;
    // And the last is an old number, on two of the pictures.
    const isOld = i === count - 1 && (sample === "long" || sample === "trouble");
    if ("as-of" in row) row["as-of"] = isOld ? NOW - 190 * MINUTE : null;
    // The day that is on the pictures is a Wednesday.
    if (name === "calendar.weekdays") row.state = i === 2 ? "on" : "off";
    if ("left" in row && typeof row.used === "number") row.left = Math.max(100 - row.used, 0);
    // Each is in one feed only: the others hide on a card that shows them all.
    if (name === "news.list") row.again = false;
    // The first two are still there.
    if (name === "alerts.history" && i < 2) row.ended = null;
    // Only who plays has a game, and only of who is gone it is known since when.
    if (name === "steam.friends") {
      if (row.state !== "In game") row.game = null;
      if (row.state !== "Offline") row.seen = null;
      row.id = `friend-${i}`;
    }
    if (name === "steam.faces") {
      row.id = `friend-${i}`;
      // Not everybody has a picture.
      if (i % 3 === 2) row.picture = null;
    }
    return row;
  });
}

function sampled(name: string, value: Value, sample: Sample, known: Known, i = 0): unknown {
  if (sample === "missing") return null;
  switch (value.type ?? "number") {
    case "number":
      return name === "n" ? i + 1 : numberOf(name, value, sample, known, i);
    case "time":
      if (name === "calendar.next.at") return NOW + 72 * MINUTE;
      if (name === "now") return NOW;
      if (TIMES[name]) return TIMES[name](i);
      // One day after the other, and a limit begins again later than now.
      if (name === "day") return NOW - (34 - i) * 24 * 60 * MINUTE;
      return name === "resets" ? NOW + (i + 1) * 97 * MINUTE : NOW - (i + 1) * 47 * MINUTE;
    case "bool":
      return !OFF[name]?.includes(sample);
    case "word":
      return STANDS[name]?.[sample] ?? wordOf(value, sample, i);
    case "id":
      // A page of the screen that comes with Sidegrid.
      if (name === "screen.page") return "pc";
      if (name === "calendar.month.now.before") return "2026-08";
      if (name === "calendar.month.now.after") return "2026-10";
      // As the rows are named, so a value that names one finds it.
      return `sidegrid-${i + 1}`;
    case "text":
      if (SOMETIMES[name] && !SOMETIMES[name].includes(sample)) return null;
      return textOf(name, sample, i);
    case "meter":
      return sample === "largest"
        ? { left: 100, right: 100 }
        : { left: 30 + ((i * 23) % 60), right: 26 + ((i * 31) % 60) };
    case "series":
      if (name === "game.frames")
        // Quick ones, some that are a little slower, and two that are seen as a stutter.
        return Array.from({ length: 240 }, (_, at) =>
          at === 71 || at === 188 ? 31 : 7.6 + Math.abs(Math.sin(at * 1.7)) * 1.8 + (at % 37 === 0 ? 4 : 0),
        );
      if (name.startsWith("audio."))
        // As music is: loud and deep, and less of what is high.
        return Array.from({ length: 32 }, (_, at) => Math.round(66 - at * 1.4 + Math.sin(at * 1.3) * 12));
      return Array.from({ length: 24 }, (_, at) => 12 + Math.sin(at / 3) * 6);
    case "picture":
    case "video":
      return `${name}-${i}`;
    case "color":
      return ["#c8542d", "#3f7fbf", "#5d9e4a"][i % 3];
    case "list":
      return rowsOf(name, value, sample, known);
    default:
      return null;
  }
}

/** How large the pictures are that aren't square, by a word of their names. */
const SIZES: [string, number, number][] = [
  ["banner", 920, 430],
  ["logo", 320, 110],
  ["poster", 300, 450],
];
/** Each is drawn once: a wall of games on many cards would keep the page busy for longer than it is waited for. */
const DRAWN = new Map<string, Promise<Blob | undefined>>();
/** A picture for a value that is one: a place for what a camera sees, and else two colours and a round, in the size such a one has. */
export function pictureOf(name: string): Promise<Blob | undefined> {
  const picture = DRAWN.get(name) ?? drawnFor(name);
  DRAWN.set(name, picture);
  return picture;
}

async function drawnFor(name: string, isPlayed = false): Promise<Blob | undefined> {
  const sized = SIZES.find(([word]) => name.includes(word));
  const isSeen = isPlayed || (!sized && isCamera(name));
  const [width, height] = isSeen ? CAMERA : sized ? [sized[1], sized[2]] : [240, 240];
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d");
  if (!context) return undefined;
  if (isSeen) {
    scene(context, name);
    return canvas.convertToBlob();
  }
  const hue = [...name].reduce((sum, letter) => sum + letter.charCodeAt(0) * 7, 0) % 360;
  context.fillStyle = `hsl(${hue} 45% 38%)`;
  // Only the letters of a logo are drawn, and what is behind it is seen.
  if (!name.includes("logo")) context.fillRect(0, 0, width, height);
  context.fillStyle = `hsl(${(hue + 50) % 360} 60% 66%)`;
  if (name.includes("logo")) {
    // As most logos are.
    context.fillStyle = "white";
    context.font = "700 44px sans-serif";
    context.textBaseline = "middle";
    context.fillText("Harbour Lights", 0, height / 2, width);
  } else {
    context.arc(width * 0.62, height * 0.55, height * 0.32, 0, 7);
    context.fill();
  }
  return canvas.convertToBlob();
}

/** The same in the place of a clip or a stream, which only a camera has: its name need not say so. */
export async function playedOf(name: string) {
  const picture = await drawnFor(name, true);
  return picture && { address: URL.createObjectURL(picture), kind: "pictures" as const };
}

/** Every value there is, of one kind. `needs` are those without which a widget only says that there is nothing to show. */
export function valuesOf(sources: SourceFile[], sample: Sample, needs: string[]): Map<string, unknown> {
  const known: Known = Object.fromEntries(
    sources.flatMap(({ values = {} }) =>
      Object.entries(values).flatMap(([name, value]) => namedOf(name).map((one) => [one, value])),
    ),
  );
  const one = ([name, value]: [string, Value]): [string, unknown] => {
    if (UNSAID.includes(name)) return [name, null];
    const isKept = sample === "missing" && needs.includes(name) && value.type !== "list";
    if (sample === "missing" && needs.includes(name) && value.type === "list")
      return [name, rowsOf(name, value, sample, known)];
    return [name, sampled(name, value, isKept ? "usual" : sample, known)];
  };
  return new Map(Object.entries(known).map(one));
}

/** What every value is, as the server says it. */
export const knownOf = (sources: SourceFile[]): WireValue[] =>
  sources.flatMap((source) =>
    Object.entries(source.values ?? {}).flatMap(([id, value]) =>
      namedOf(id).map(
        (one) =>
          ({
            ...value,
            id: one,
            source: "sample",
            label: value.label ?? id,
            type: value.type ?? "number",
          }) as WireValue,
      ),
    ),
  );

/** What isn't kept and has a graph all the same, drawn as when the card has been there for a while. */
const WATCHED = new Set(["heart.rate"]);

/** What is read now of a value that keeps its readings, by its name: also a field of a row, such as gpus.sidegrid-1.load. */
export function nowOf(name: string, values: ReadonlyMap<string, unknown>, known: WireValue[]): unknown {
  // One that keeps none has only what was read since the page opened.
  if (!WATCHED.has(name) && known.some((value) => value.id === name && !value.history)) return undefined;
  if (values.has(name)) return values.get(name);
  const [field, key, ...list] = name.split(".").reverse();
  const id = list.reverse().join(".");
  const of = known.find((value) => value.id === id && value.fields?.[field]?.history);
  return of && within(values.get(id), [key, field], of.key ?? "id");
}

/** Readings that go up and down on their way to what is read now. */
export function historyOf(name: string, minutes: number, now: unknown, above?: number): WireHistory | undefined {
  if (typeof now !== "number") return undefined;
  const [span, count] = [minutes * MINUTE, 120];
  const from = NOW - span;
  const points = Array.from({ length: count }, (_, i): [number, number, number, number] => {
    const at = now * (0.72 + 0.16 * Math.sin(i / 6) + 0.12 * Math.sin(i / 1.7) * Math.cos(i / 11));
    return [from + (i * span) / count, at, at, at];
  });
  const all = points.map(([, value]) => value);
  const [min, max] = [Math.min(...all), Math.max(...all)];
  const mean = all.reduce((sum, value) => sum + value, 0) / count;
  const high = all.filter((one) => above !== undefined && one > above).length;
  const time = above === undefined ? undefined : { above: Math.round((high / count) * minutes * 60) };
  return { name, from, to: NOW, step: Math.round(span / count), points, min, mean, max, ...time };
}
