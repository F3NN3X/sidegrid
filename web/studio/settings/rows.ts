// Every setting there is to choose, and whatever else stands among them, in words. A setting is here only when something does what it says:
// what isn't here, and why, is in rows.test.ts. What each is changed with is in ways.tsx.
import type { IconName } from "../../ui/icon.tsx";

export const GROUPS = [
  { id: "start", title: "Start", icon: "power" },
  { id: "look", title: "Look", icon: "palette" },
  { id: "units", title: "Units and time", icon: "clock" },
  { id: "network", title: "Network", icon: "network" },
  { id: "updates", title: "Updates", icon: "download" },
  { id: "backups", title: "Backups", icon: "backup" },
  { id: "safety", title: "Safety", icon: "shield" },
  { id: "trouble", title: "Troubleshoot", icon: "wrench" },
  { id: "about", title: "About", icon: "info" },
] as const satisfies { id: string; title: string; icon: IconName }[];
export type Group = (typeof GROUPS)[number]["id"];

export interface Row {
  id: RowId;
  group: Group;
  title: string;
  hint?: string;
  /** What else somebody can look for. */
  words?: string;
  /** Where it is in the settings. */
  path?: string;
  /** Only the app does it: in a browser it isn't there. */
  isOfApp?: boolean;
}

const ALL = [
  {
    id: "login",
    group: "start",
    title: "Start with Windows",
    hint: "It starts in the tray when you sign in, so your displays come on by themselves.",
    words: "autostart boot login",
    path: "start.login",
    isOfApp: true,
  },
  {
    id: "open",
    group: "start",
    title: "Open the studio when Sidegrid starts",
    hint: "Off: only the tray. Start Sidegrid once more, or use the tray, to open the studio.",
    words: "window launch",
    path: "start.open",
    isOfApp: true,
  },
  {
    id: "tray",
    group: "start",
    title: "Stay in the tray when the last window closes",
    hint: "Your displays go on. Off: Sidegrid ends then, and your displays with it.",
    words: "background quit exit close",
    path: "start.tray",
    isOfApp: true,
  },
  {
    id: "bounds",
    group: "start",
    title: "Remember where windows were",
    hint: "Each window opens at the size and place it had.",
    words: "position size",
    path: "start.bounds",
    isOfApp: true,
  },
  {
    id: "terminal",
    group: "start",
    title: "The sidegrid command in the terminal",
    hint: "For whoever makes widgets and themes: it checks, draws and packs them. A folder of its own is added to your PATH for it, and goes from there with Sidegrid.",
    words: "path cli command line developer",
    isOfApp: true,
  },
  {
    id: "first",
    group: "start",
    title: "The first start",
    hint: "Your values, a display and a screen, step by step. What you have stays as it is.",
    words: "setup wizard begin again welcome",
  },
  {
    id: "mode",
    group: "look",
    title: "Sidegrid's own windows",
    hint: "What a display looks like is its theme.",
    words: "dark light mode colour theme appearance",
    path: "look.mode",
  },
  {
    id: "zoom",
    group: "look",
    title: "Size of text and buttons",
    hint: "In Sidegrid's own windows. The displays stay as they are.",
    words: "zoom scale larger smaller font",
    path: "look.zoom",
    isOfApp: true,
  },
  {
    id: "temperature",
    group: "units",
    title: "Temperature",
    words: "celsius fahrenheit degrees weather",
    path: "units.temperature",
  },
  {
    id: "wind",
    group: "units",
    title: "Wind",
    words: "speed miles kilometres knots weather",
    path: "units.wind",
  },
  {
    id: "bits",
    group: "units",
    title: "Network speed",
    hint: "Bits are what internet connections are sold in. Drives stay in bytes.",
    words: "bits bytes mbps internet download upload",
    path: "units.network",
  },
  {
    id: "clock",
    group: "units",
    title: "Clock",
    hint: "Everywhere a time is shown, except on a clock that has a choice of its own.",
    words: "time 12 24 hours am pm",
    path: "units.clock",
  },
  {
    id: "seconds",
    group: "units",
    title: "Seconds on the island",
    hint: "Where the island has no choice of its own. A clock on a card has its own setting for it.",
    words: "time clock",
    path: "units.showSeconds",
  },
  {
    id: "date",
    group: "units",
    title: "Language of dates",
    hint: "The names of days and months, and their order.",
    words: "locale region format",
    path: "units.date",
  },
  {
    id: "week",
    group: "units",
    title: "First day of the week",
    words: "monday sunday saturday calendar",
    path: "units.week",
  },
  {
    id: "server",
    group: "network",
    title: "The server",
    hint: "Your displays get everything from it. When it starts again they wait a few seconds and go on by themselves.",
    words: "running restart address displays connected",
  },
  {
    id: "restart",
    group: "network",
    title: "Start the server again when it stops by itself",
    hint: "Your displays come back without you then. Off: they wait until you open Sidegrid from the tray.",
    words: "crash fault automatic",
    path: "network.restart",
    isOfApp: true,
  },
  {
    id: "others",
    group: "network",
    title: "Let other devices connect",
    hint: "A tablet or a phone in your network can be a display then. Devices in your network get an answer, and in a VPN such as Tailscale. The internet doesn't. Off: only this PC.",
    words: "lan wifi firewall tablet phone",
    path: "network.others",
  },
  {
    id: "edit",
    group: "network",
    title: "Other PCs may edit",
    hint: "A PC that you let in by its code, under Screens, can change your screens, widgets, themes and library in its browser. Off: only this PC, and whoever is connected is out at once.",
    words: "studio laptop remote edit browser",
    path: "network.edit",
  },
  {
    id: "port",
    group: "network",
    title: "Port",
    hint: "Another one is only needed when a program on this PC has this one.",
    words: "address number",
    path: "network.port",
  },
  {
    id: "names",
    group: "network",
    title: "Other names of this PC",
    hint: "Sidegrid answers only to names it knows. Add one that your router or your own name server gives this PC.",
    words: "host dns domain",
    path: "network.names",
  },
  {
    id: "pages",
    group: "network",
    title: "Pages in your own network",
    hint: "Where the Web page widget may show pages from, beside the internet. A display knows a new one once its page is loaded again. While other devices may connect, every device in your network can see these addresses.",
    words: "web page widget iframe home assistant address",
    path: "network.pages",
  },
  {
    id: "sensors",
    group: "network",
    title: "Address of the sensor program",
    hint: "Rust Panel or InfoPanel. Left empty, Sidegrid finds it on this PC by itself. Data sources shows how it is doing.",
    words: "data api rust panel infopanel readings",
    path: "network.data.address",
  },
  {
    id: "update",
    group: "updates",
    title: "This version",
    hint: "Its numbers are the year, the month with the day, and which one of that day it is.",
    words: "new newer install look check",
    isOfApp: true,
  },
  {
    id: "channel",
    group: "updates",
    title: "Which versions",
    hint: "A beta comes sooner and can have faults. With betas you get the finished versions too.",
    words: "channel stable beta early preview",
    path: "updates.channel",
    isOfApp: true,
  },
  {
    id: "check",
    group: "updates",
    title: "Look for updates",
    hint: "When Sidegrid starts, and once a day. Nothing is installed before you say so.",
    words: "automatic check",
    path: "updates.check",
    isOfApp: true,
  },
  {
    id: "fetch",
    group: "updates",
    title: "Fetch them in the background",
    hint: "Then an update is here already when you want it. Off: it is fetched when you install it.",
    words: "download automatic",
    path: "updates.download",
    isOfApp: true,
  },
  {
    id: "packages",
    group: "updates",
    title: "Update packages by themselves",
    hint: "Those from Themely, and only when they want to do nothing more. Off: you update them in the Marketplace. Sidegrid goes on asking Themely what was taken back.",
    words: "marketplace plugins themes widgets themely automatic",
    path: "updates.packages",
  },
  {
    id: "backup",
    group: "backups",
    title: "Make a backup",
    hint: "One file on this PC with your screens, widgets, themes, library, displays, connections and settings. Passwords and keys are never in it.",
    words: "save copy safe export",
  },
  {
    id: "backups",
    group: "backups",
    title: "The backups there are",
    hint: "Sidegrid makes one by itself before an update, and before it puts another one back. Of those the last ten stay. Any other one stays until you delete it.",
    words: "restore put back undo older delete version",
  },
  {
    id: "bring",
    group: "backups",
    title: "Use a backup from a file",
    hint: "From another PC, or one you kept elsewhere. It is looked through and comes in the list. Nothing is changed before you put it back.",
    words: "import move other new pc zip restore",
  },
  {
    id: "scripts",
    group: "safety",
    title: "Scripts of widgets and themes",
    hint: "Some widgets and effects are small programs, also those that others made. Each runs in a closed room, without your files and without the network. Off: such a widget says so instead, and such an effect isn't there.",
    words: "javascript code effects plugins",
    path: "safety.scripts",
  },
  {
    id: "programs",
    group: "safety",
    title: "Start programs from a display",
    hint: "A key on a display can then start the programs below, on this PC and as you. Whoever stands at the display can press it.",
    words: "commands run launch open application exe",
    path: "safety.commands",
  },
  {
    id: "allowed",
    group: "safety",
    title: "Programs a key may start",
    hint: "You allow each one with all it is started with. A display only says which of these it is, and nothing it sends reaches the program.",
    words: "commands approved allow list run launch application exe arguments",
    path: "safety.approved",
  },
  {
    id: "trial",
    group: "safety",
    title: "Only write down what would start",
    hint: "To try your keys: what is pressed is in the list below, and nothing starts.",
    words: "test commands dry run programs",
    path: "safety.try",
  },
  {
    id: "starts",
    group: "safety",
    title: "What keys started",
    hint: "The newest first, with the display it came from. The last 200 are kept on this PC, and are in no backup.",
    words: "log history commands programs",
  },
  {
    id: "stream",
    group: "safety",
    title: "Start and stop the stream in OBS or Meld Studio",
    hint: "A key on a display can do it then. One wrong press, and you are live for everybody or your stream is over.",
    words: "live twitch youtube broadcast",
    path: "safety.stream",
  },
  {
    id: "agents",
    group: "safety",
    title: "Answer coding agents from a display",
    hint: "Whoever stands at the display can then let an agent change files or start programs on this PC. It counts for the displays that have it on too, in Screens.",
    words: "claude codex allow permission ai",
    path: "safety.agents",
  },
  {
    id: "log",
    group: "trouble",
    title: "The log",
    hint: "What Sidegrid wrote down, the newest at the end. There can be names and addresses of yours in it: look before you give it to anybody.",
    words: "messages errors file folder",
  },
  {
    id: "debug",
    group: "trouble",
    title: "Write more in the log",
    hint: "For finding a fault. Turn it on, do what goes wrong once more, and read the log.",
    words: "debug verbose",
    path: "debug",
  },
  {
    id: "tools",
    group: "trouble",
    title: "The browser's tools",
    hint: "For whoever makes widgets or looks for a fault in the studio. They open only while more is written in the log.",
    words: "devtools inspector console developer",
    isOfApp: true,
  },
  {
    id: "report",
    group: "trouble",
    title: "A report for whoever helps you",
    hint: "Versions, numbers and how everything is doing, with the lines of the log that name nothing of yours: no names, addresses or keys. You see all of it first, and Sidegrid sends it to nobody.",
    words: "summary copy save version support diagnostics",
  },
  {
    id: "folder",
    group: "trouble",
    title: "Everything of yours",
    hint: "Your screens, themes, pictures and settings are in one folder.",
    words: "data folder files location",
  },
  {
    id: "fault",
    group: "trouble",
    title: "Something is wrong with Sidegrid",
    hint: "Say what you did and what you saw, with the report from above. Everybody can read it there.",
    words: "bug issue report help github",
  },
  {
    id: "reset",
    group: "trouble",
    title: "Reset everything",
    hint: "Your screens, settings, displays and connections go. What is there now goes into a backup first.",
    words: "delete erase begin again factory defaults start over",
  },
  { id: "version", group: "about", title: "Sidegrid", words: "version number" },
  { id: "news", group: "about", title: "What is new", words: "changelog changes version" },
  {
    id: "licences",
    group: "about",
    title: "Licences",
    hint: "Sidegrid is made with the work of many others.",
    words: "license open source fonts icons libraries weather credits",
  },
  { id: "website", group: "about", title: "Website", words: "homepage internet" },
] as const satisfies (Omit<Row, "id"> & { id: string })[];
export type RowId = (typeof ALL)[number]["id"];
export const ROWS: readonly Row[] = ALL;

/** What has all the words in it that were typed. Those with them in their name come first. */
export function search(typed: string, rows: readonly Row[]): Row[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const has = (text: string) => words.every((word) => text.toLowerCase().includes(word));
  const groupOf = (row: Row) => GROUPS.find(({ id }) => id === row.group)?.title;
  const found = rows.filter((row) => has([row.title, row.hint, row.words, groupOf(row)].join(" ")));
  return [...found.filter(({ title }) => has(title)), ...found.filter(({ title }) => !has(title))];
}
