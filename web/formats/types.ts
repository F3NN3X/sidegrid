/* Generated from schemas/ by tools/formats.mjs. Generated, never edited. */

/**
 * What happens on a touch, or when a rule says so.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Action".
 */
export type Action = OpenPage | ShowScreen | Remember | Command | MoreKeys | FillDisplay;
/**
 * Text with values in braces: "{this.name}", "{item.at:ago}", "{this.used of this.total}".
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Template".
 */
export type Template = string;
/**
 * The name of a value: this.cpu, cpu.load, item.name, set.hot, my.open. A part can be filled in: this.games.{set.league}. When a choice fills in all of it, its option none stands for no value. In a screen, a plugin's value is pkg.publisher.name.connection.path, with your own connection's name; in a package's ready-made screen the connection is *, which stands for the one the app asks for when the screen is added.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ValueName".
 */
export type ValueName = string;
/**
 * An icon's name, or "{item.kind}" for one that follows a value.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Icon".
 */
export type Icon = IconName | string;
/**
 * The icons that come with Sidegrid. A theme may redraw any of them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "IconName".
 */
export type IconName =
  | "alert"
  | "back"
  | "battery"
  | "bell"
  | "bluetooth"
  | "bolt"
  | "box"
  | "calendar"
  | "camera"
  | "chart"
  | "chat"
  | "check"
  | "clear"
  | "clock"
  | "close"
  | "cloud"
  | "coin"
  | "cpu"
  | "database"
  | "disk"
  | "down"
  | "download"
  | "drizzle"
  | "drop"
  | "eye"
  | "fan"
  | "file"
  | "fog"
  | "folder"
  | "full-screen"
  | "game"
  | "gear"
  | "globe"
  | "gpu"
  | "headphones"
  | "headset"
  | "heart"
  | "heat"
  | "home"
  | "key"
  | "keyboard"
  | "laptop"
  | "light"
  | "link"
  | "list"
  | "lock"
  | "memory"
  | "mic"
  | "monitor"
  | "moon"
  | "mouse"
  | "music"
  | "mute"
  | "network"
  | "news"
  | "next"
  | "pause"
  | "phone"
  | "picture"
  | "play"
  | "plus"
  | "power"
  | "prev"
  | "rain"
  | "record"
  | "refresh"
  | "robot"
  | "scene"
  | "search"
  | "server"
  | "shield"
  | "sliders"
  | "snow"
  | "speaker"
  | "star"
  | "storm"
  | "sun"
  | "terminal"
  | "timer"
  | "train"
  | "trophy"
  | "unlock"
  | "up"
  | "upload"
  | "usb"
  | "user"
  | "users"
  | "video"
  | "volume"
  | "weather"
  | "wifi"
  | "wind";
/**
 * One action, several that follow each other, or the name of a setting or field that holds them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Actions".
 */
export type Actions =
  | Action
  | [Action]
  | [Action, Action]
  | [Action, Action, Action]
  | [Action, Action, Action, Action]
  | [Action, Action, Action, Action, Action]
  | [Action, Action, Action, Action, Action, Action]
  | [Action, Action, Action, Action, Action, Action, Action]
  | [Action, Action, Action, Action, Action, Action, Action, Action]
  | ValueName;
/**
 * A name: small letters, digits and dashes, at most 48, not starting with a dash.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Id".
 */
export type Id = string;
/**
 * Something that is true or not. A name alone: there is one, and it isn't empty, off or 0. With ! in front: the opposite.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Condition".
 */
export type Condition = ValueName | Comparison | AllOf | AnyOf;
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ConditionOneOrMore".
 */
export type ConditionOneOrMore = ConditionScalar | [ConditionScalar, ...ConditionScalar[]];
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ConditionScalar".
 */
export type ConditionScalar = string | number | boolean;
/**
 * An end of a scale: a number, the name of another value, or auto for one that follows the readings.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Bound".
 */
export type Bound = number | "auto" | ValueName;
/**
 * How serious it is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Severity".
 */
export type Severity = "info" | "warning" | "danger";
/**
 * Something in a package: sidegrid/cpu for what comes with Sidegrid, f3nn3x.proxmox/node for a package's, mine/desk-gauge for your own.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "PartName".
 */
export type PartName = string;
/**
 * The version of Sidegrid that saved the file. Sidegrid writes it: an older one that can't read the file leaves it as it is, and says so.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SavedBy".
 */
export type SavedBy = string;
/**
 * An icon by name, a picture, or a few letters.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "AnyIcon".
 */
export type AnyIcon = IconName | Picture | Letters;
/**
 * A picture or a video: files/desk.webp beside this file, mine/desk.webp from your own library, an https address, or {media.cover} for one that follows a value, with a file's ending after it if you like: {media.cover}.png. Sidegrid fetches what is at an address and keeps it, so a display never goes there: a PNG, JPEG or WebP, by a public name, and with no value in the address.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Picture".
 */
export type Picture = string;
/**
 * One question to the connection: a path under its address, in which fields and names in braces are filled in. Of a device that speaks SNMP: values or a table.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Request".
 */
export type Request = string | RequestOptions | SnmpValues | SnmpTable;
/**
 * One value of a device, by its OID with all its parts, such as 1.3.6.1.2.1.1.5.0.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SnmpValue".
 */
export type SnmpValue = string | SnmpValueOptions;
/**
 * One column of a table, by its number.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SnmpColumn".
 */
export type SnmpColumn = number | SnmpColumnOptions;
/**
 * How a connection signs in. The app does it. The plugin's code never sees the key. A sign-in whose secret was left empty is not sent.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Auth".
 */
export type Auth = BearerAuth | BasicAuth | HeaderAuth | QueryAuth | SessionAuth;
/**
 * true, false, or a value that is on or off.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SwitchOrName".
 */
export type SwitchOrName = boolean | ValueName;
/**
 * What a state means. current is the one that's chosen, or going on now. up and down only say which way something went: they have the colours of ok and danger, and are never an alarm. The theme decides how it looks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "StateWord".
 */
export type StateWord = "ok" | "info" | "warning" | "danger" | "on" | "off" | "current" | "up" | "down";
/**
 * When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit: a number, or the setting that has it, such as set.hot. Without any of them it never has a colour.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementLevels".
 */
export type ElementLevels =
  | ("load" | "temp" | "drive-temp" | "full")
  | {
      /**
       * Worth a look.
       */
      lit?: number | ValueName;
      /**
       * Not good.
       */
      warning?: number | ValueName;
      /**
       * Wrong.
       */
      danger?: number | ValueName;
      /**
       * Low is what's bad: each level starts at its number and goes down.
       */
      low?: true;
    };
/**
 * The base unit of a number. Always this one, never a multiple: B/s and not KB/s, m and not km, Wh and not kWh. What is large or small is written in a unit that fits: 1500 m as 1.5 km, 0.4 m as 40 cm. B counts in thousands, iB in 1024. mm stays mm, as for rain.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Unit".
 */
export type Unit =
  | "%"
  | "°C"
  | "W"
  | "V"
  | "A"
  | "Hz"
  | "rpm"
  | "bpm"
  | "fps"
  | "B"
  | "iB"
  | "B/s"
  | "bit/s"
  | "s"
  | "ms"
  | "m/s"
  | "m"
  | "mm"
  | "g"
  | "l"
  | "Wh"
  | "ppm"
  | "lx"
  | "hPa"
  | "usd"
  | "dB";
/**
 * How a value is written. Left out, the unit decides. Of a moment, y, mo and md are the whole years, months and days between it and now, and calendar the two largest of them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ValueFormat".
 */
export type ValueFormat =
  | "int"
  | "1"
  | "2"
  | "3"
  | "compact"
  | "signed"
  | "time"
  | "hours"
  | "days"
  | "ago"
  | "until"
  | "clock"
  | "seconds"
  | "short"
  | "day"
  | "daynumber"
  | "weekday"
  | "letter"
  | "date"
  | "month"
  | "calendar"
  | "y"
  | "mo"
  | "md"
  | "d"
  | "h"
  | "m"
  | "s";
/**
 * How far back, in minutes: a number or a setting.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Minutes".
 */
export type Minutes = number | ValueName;
/**
 * What a surface is filled with. A list is layers, the top one first. null takes it away.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Fill".
 */
export type Fill =
  | FillLayer
  | [FillLayer]
  | [FillLayer, FillLayer]
  | [FillLayer, FillLayer, FillLayer]
  | [FillLayer, FillLayer, FillLayer, FillLayer]
  | [FillLayer, FillLayer, FillLayer, FillLayer, FillLayer]
  | [FillLayer, FillLayer, FillLayer, FillLayer, FillLayer, FillLayer]
  | [FillLayer, FillLayer, FillLayer, FillLayer, FillLayer, FillLayer, FillLayer]
  | [FillLayer, FillLayer, FillLayer, FillLayer, FillLayer, FillLayer, FillLayer, FillLayer]
  | null;
/**
 * One layer of a fill.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "FillLayer".
 */
export type FillLayer = Color | Gradient | Pattern | ImageFill | DrawingFill;
/**
 * A role, one of your own names (my-brass), or either at a share: accent/40. #rrggbb works, but belongs under colors, where palettes and people can change it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Color".
 */
export type Color = string;
/**
 * The edge of a box. null takes it away.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Line".
 */
export type Line = Color | null | LineStyle;
/**
 * What a line is drawn in: one colour, or a gradient.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "LineColor".
 */
export type LineColor = Color | LineGradient;
/**
 * squircle 12, round 12, cut 12, notch 12, scoop 12 or square. A number alone is round. A share of the box: cut 50% 25%.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Corner".
 */
export type Corner = number | string;
/**
 * One, or several with the top one first. null takes it away.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Shadows".
 */
export type Shadows =
  | null
  | Shadow
  | [Shadow]
  | [Shadow, Shadow]
  | [Shadow, Shadow, Shadow]
  | [Shadow, Shadow, Shadow, Shadow]
  | [Shadow, Shadow, Shadow, Shadow, Shadow]
  | [Shadow, Shadow, Shadow, Shadow, Shadow, Shadow];
/**
 * Light round it. null takes it away.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Glow".
 */
export type Glow = null | GlowStyle;
/**
 * A colour the user picks: a role of the theme, or #rrggbb.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "FreeColor".
 */
export type FreeColor = string;
/**
 * Light round what is drawn.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SoundGlow".
 */
export type SoundGlow = "none" | "soft" | "strong";
/**
 * When a number is worth a colour. A name shared by the whole app (load, temp, drive-temp, full), or the numbers each level starts at, in the value's own unit. Without any of them it never has a colour.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Levels".
 */
export type Levels =
  | ("load" | "temp" | "drive-temp" | "full")
  | {
      /**
       * Worth a look.
       */
      lit?: number;
      /**
       * Not good.
       */
      warning?: number;
      /**
       * Wrong.
       */
      danger?: number;
      /**
       * Low is what's bad: each level starts at its number and goes down.
       */
      low?: true;
    };
/**
 * The colour of a line in a graph.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SeriesRole".
 */
export type SeriesRole = "lit" | "series-1" | "series-2" | "series-3" | "series-4" | "series-5" | "series-6";
/**
 * One building block of a widget. Its first word says which.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Element".
 */
export type Element =
  | Col
  | Row
  | Heading
  | Text
  | Number
  | Stat
  | Symbol
  | Lamp
  | Gauge
  | Rings
  | Bar
  | Range
  | Meter
  | Spectrum
  | Trend
  | Chart
  | Heat
  | Blocks
  | Share
  | Swatch
  | Repeat
  | Table
  | Timeline
  | Clock
  | Compass
  | Sunpath
  | Image
  | Video
  | Art
  | Web
  | Button
  | Fader
  | Toggle
  | Divider
  | Draw
  | PieceElement;
/**
 * How sound by pitch is drawn. bars grow from the foot, and segments and dots are bars made of steps. line goes from pitch to pitch. mirror has the bars up and down from the middle, and wave three curves over each other. radial has spokes round a disc, and blob is a soft shape that swells. scroll is how loud it was in the last seconds, and runs to the left.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SoundStyle".
 */
export type SoundStyle = "bars" | "segments" | "dots" | "line" | "mirror" | "wave" | "radial" | "blob" | "scroll";
/**
 * The ends of bars and spokes. round is round where they grow, pill at both ends.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SoundEnds".
 */
export type SoundEnds = "square" | "round" | "pill";
/**
 * How thick the line of line and wave is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SoundLine".
 */
export type SoundLine = "thin" | "medium" | "thick";
/**
 * What it is coloured in. one is the colour of what stands out. across, up and round are gradients of three colours: what stands out, series-2 and series-3, from low to high pitches, from where bars grow, and from the middle. The others are by how loud it is: levels in the theme's ok, warning and danger, ramp in the three colours, and thermal, viridis, magma, ice, synth and mono in colours of their own.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SoundColoring".
 */
export type SoundColoring =
  "one" | "across" | "up" | "round" | "levels" | "ramp" | "thermal" | "viridis" | "magma" | "ice" | "synth" | "mono";
/**
 * What a colour is for.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ColorRole".
 */
export type ColorRole =
  | "screen"
  | "card"
  | "line"
  | "title"
  | "label"
  | "text"
  | "accent"
  | "lit"
  | "ok"
  | "warning"
  | "danger"
  | "info"
  | "dim"
  | "off"
  | "on"
  | "track"
  | "ink"
  | "shadow"
  | "series-1"
  | "series-2"
  | "series-3"
  | "series-4"
  | "series-5"
  | "series-6";
/**
 * A colour as it's written under colors: #rrggbb, the name of another colour, or a mix of two.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ColorSource".
 */
export type ColorSource = string | Mix;
/**
 * One thing a command needs to know: its type as a word, or the type with more. As a word it can be left out.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "CommandParameter".
 */
export type CommandParameter = ("text" | "number" | "bool") | Parameter;
/**
 * Something the user fills in for a connection.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ConnectionField".
 */
export type ConnectionField = TextField | SecretField | NumberField | SwitchField | ChoiceField | WordsField;
/**
 * What each item of a list setting has.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ListField".
 */
export type ListField =
  | SwitchSetting
  | NumberSetting
  | ChoiceSetting
  | TextSetting
  | TimeSetting
  | ValueSetting
  | ValuesSetting
  | IconSetting
  | PictureSetting
  | ActionSetting;
/**
 * A theme, with the palette and options chosen for it. Changes to a theme are kept apart, so they follow it to every screen.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ThemeChoice".
 */
export type ThemeChoice = PartName | ThemeWithOptions;
/**
 * Everything a theme can style.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Part".
 */
export type Part =
  | "screen"
  | "card"
  | "heading"
  | "index"
  | "title"
  | "rule"
  | "note"
  | "icon"
  | "number"
  | "decimals"
  | "unit"
  | "lamp"
  | "avatar"
  | "spectrum"
  | "label"
  | "text"
  | "chip"
  | "list"
  | "row"
  | "row-head"
  | "bar"
  | "bar-fill"
  | "button"
  | "toggle"
  | "fader"
  | "tab"
  | "divider"
  | "cover"
  | "art"
  | "tile"
  | "block"
  | "now"
  | "heat"
  | "trend"
  | "alert"
  | "island";
/**
 * When a style counts. up and down are values that went up or down. pressed is a finger on it right now.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "PartState".
 */
export type PartState =
  | "normal"
  | "big"
  | "dial"
  | "icon"
  | "ok"
  | "up"
  | "down"
  | "info"
  | "warning"
  | "danger"
  | "missing"
  | "on"
  | "off"
  | "current"
  | "odd"
  | "pressed";
/**
 * One thing in the rail.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "RailItem".
 */
export type RailItem = RailPages | RailSpace | RailKey | RailWidget;
/**
 * Something the user can choose for a widget. Read it as set. and its id.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Setting".
 */
export type Setting =
  | SwitchSetting
  | NumberSetting
  | ChoiceSetting
  | TextSetting
  | TimeSetting
  | ValueSetting
  | ValuesSetting
  | IconSetting
  | PictureSetting
  | ActionSetting
  | ListSetting;
/**
 * A line under the text. null takes it away.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Underline".
 */
export type Underline = null | UnderlineStyle;
/**
 * A number, or "{depth}" for one the user sets under options.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Tunable".
 */
export type Tunable = number | string;
/**
 * Turns to the page after this one, or before it, all the way round.
 */
export type WireControlTurn = "next" | "back";
export type WireLack = "missing" | "changed" | "busy" | "unfit" | "pulled" | "unvouched";

export interface Formats {}
/**
 * Opens a page of the screen.
 */
export interface OpenPage {
  page: Template;
}
/**
 * Shows another screen.
 */
export interface ShowScreen {
  screen: Template;
}
/**
 * Changes what the widget remembers.
 */
export interface Remember {
  /**
   * Changes the widget's own memory (my).
   */
  remember: {
    [k: string]: string | number | boolean;
  };
}
/**
 * Sends a command.
 */
export interface Command {
  do: ValueName;
  /**
   * What the command needs to know. Text may hold values in braces.
   */
  with?: {
    [k: string]: string | number | boolean;
  };
}
/**
 * Shows more keys to choose from.
 */
export interface MoreKeys {
  /**
   * Opens more keys to choose from.
   *
   * @minItems 1
   * @maxItems 24
   */
  keys: [Key, ...Key[]];
}
export interface Key {
  title?: Template;
  icon?: Icon;
  tap: Actions;
}
/**
 * Has this card fill the display, or go back when it does. A button on it and Escape close it, and so does another page or a display that dims.
 */
export interface FillDisplay {
  /**
   * After so many minutes without a touch it goes back by itself. 0: it stays until somebody closes it.
   */
  full: number;
}
/**
 * What a touch does.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ActionSetting".
 */
export interface ActionSetting {
  /**
   * Which kind of setting.
   */
  type: "action";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  default?: Actions;
}
/**
 * What a value is, held against something. More than one of these: all of them.
 */
export interface Comparison {
  value: ValueName;
  is?: ConditionOneOrMore;
  not?: ConditionOneOrMore;
  above?: Bound;
  below?: Bound;
  /**
   * The text or the list contains this.
   */
  has?: string | number;
  /**
   * Nobody knows it: the source stopped, or never said.
   */
  missing?: true;
  /**
   * It has just become something else. For alerts, and for the island's rules.
   */
  changes?: true;
}
/**
 * True when all of them are.
 */
export interface AllOf {
  /**
   * Every one of these.
   *
   * @minItems 1
   */
  all: [Condition, ...Condition[]];
}
/**
 * True when at least one of them is.
 */
export interface AnyOf {
  /**
   * At least one of these.
   *
   * @minItems 1
   */
  any: [Condition, ...Condition[]];
}
/**
 * Something that calls for attention when it happens.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Alert".
 */
export interface Alert {
  id: Id;
  /**
   * Its name, and what it says when there's no text.
   */
  title: string;
  severity: Severity;
  when?: Condition;
  notice?: NoticeFilter;
  /**
   * Seconds it has to hold first. Left out: 0, it comes at once.
   */
  for?: number;
  until?: Condition;
  /**
   * Seconds after it's over before it may come back. Left out: 0, it may come back at once.
   */
  again?: number;
  text?: Template;
  look?: AlertLook;
  /**
   * Cards that light up: those that show the value (auto), or these. Left out: nothing lights up.
   */
  highlight?: "auto" | [Id, ...Id[]];
  go?: AlertPage;
  /**
   * Only on these screens. Left out: on all.
   *
   * @minItems 1
   */
  screens?: [PartName, ...PartName[]];
  /**
   * Kept, but not used. Left out: false, it is used.
   */
  off?: boolean;
}
/**
 * Instead of when: a Windows notification.
 */
export interface NoticeFilter {
  /**
   * Only from these programs. Left out: all that are allowed.
   *
   * @maxItems 60
   */
  apps?: string[];
  /**
   * Never from these. Left out: none are left out.
   *
   * @maxItems 60
   */
  without?: string[];
  /**
   * The title or the text contains this. Left out: any.
   */
  has?: string;
}
/**
 * How an alert is shown.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "AlertLook".
 */
export interface AlertLook {
  /**
   * auto takes the island where there is one, and a card elsewhere. Left out: auto.
   */
  style?: "auto" | "island" | "card" | "banner" | "full";
  /**
   * Where a card or a banner stands. Left out: t, the top middle.
   */
  at?: "tl" | "t" | "tr" | "l" | "c" | "r" | "bl" | "b" | "br";
  /**
   * What happens to the page behind it. Left out: nothing.
   */
  behind?: "nothing" | "dim" | "blur";
  /**
   * How big it is. Left out: M.
   */
  size?: "S" | "M" | "L";
  /**
   * How long it stays. 0: until somebody has seen it. Left out: 8.
   */
  seconds?: number;
}
/**
 * The page the displays go to when it comes. Left out: the displays stay where they are.
 */
export interface AlertPage {
  page: Id;
  screen?: PartName;
  /**
   * Goes back to where the display was once the alert is over or somebody has seen it.
   */
  back?: boolean;
}
/**
 * state/alerts.json: every alert, and how they are shown.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Alerts".
 */
export interface Alerts {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * No alerts at all. Left out: false.
   */
  off?: boolean;
  look?: AlertLook;
  quiet?: QuietHours;
  /**
   * Every alert.
   *
   * @maxItems 300
   */
  alerts: Alert[];
}
/**
 * Hours when alerts keep quiet. Left out: there are none.
 */
export interface QuietHours {
  /**
   * Such as 22:00.
   */
  from: string;
  /**
   * May be the next morning.
   */
  to: string;
  severity?: Severity;
}
/**
 * dev/answer.json: saved answers, so a plugin can be tried without its server. Never packed. Made-up names and addresses only.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Answer".
 */
export interface Answer {
  connection?: Id;
  /**
   * What the user would have filled in. Never a real secret.
   */
  fields?: {};
  /**
   * Each path that is asked, with its answer. null when it isn't there. A question that is sent can have its own name in place of its path, such as report.top: the ask, a dot, and the name under get.
   */
  answers: {};
  /**
   * What an ask with watches is told that pages show, by the name as it stands in watches.
   */
  watched?: {
    /**
     * @maxItems 50
     */
    [k: string]: string[];
  };
  /**
   * The messages of each connection under live, by its name. They are given to the function one after the other, as after signing in.
   */
  live?: {
    /**
     * @maxItems 1000
     */
    [k: string]: ({} | unknown[] | string | number | boolean)[];
  };
}
export interface Letters {
  /**
   * One to three letters.
   */
  letters: string;
}
/**
 * The theme's picture of the weather.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Art".
 */
export interface Art {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  art: ValueName;
}
/**
 * What is asked together, and how often. plugin.js has a function with the same name that turns the answers into values. It gets the answers by the names in get, and in its second argument `last`: the raw answers of the asks that came before, as the server sent them, by ask name and then answer name (last.storage.volumes). An ask whose answer is missing is not in last.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Ask".
 */
export interface Ask {
  /**
   * Seconds between.
   */
  every: number;
  /**
   * Seconds until the last reading is too old to show. Ten times every when left out.
   */
  keep?: number;
  /**
   * The ask that has to be done before this one, by its name.
   */
  after?: string;
  /**
   * The connection under `live` that this ask stands in for, by its name. It rests while that one works.
   */
  whenDown?: string;
  connection?: Id;
  /**
   * What to ask, by the name the answer gets.
   */
  get?: {
    [k: string]: Request;
  };
  /**
   * What the function may ask afterwards, such as once for each server: nodes/{node}/status.
   */
  then?: {
    [k: string]: string;
  };
  /**
   * Names under values with one *, such as plays.*. The function gets in its second argument `watched`: for each of these names a list of what stands for its * in what open pages show now, as watched["plays.*"]. 50 at most in all. When there is a new one, the ask is done at once. Whoever installs the plugin is told of it.
   *
   * @minItems 1
   * @maxItems 8
   */
  watches?:
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string];
}
export interface RequestOptions {
  /**
   * Where it goes: a path under the address of the connection. Fields and names in braces are filled in.
   */
  path: string;
  /**
   * true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it.
   */
  mayFail?: boolean;
  /**
   * How the answer is read. json when left out.
   */
  as?: "json" | "text";
  /**
   * Only for a question that has to be sent and changes nothing on the server. Whoever installs the plugin is told of it. Left out: GET.
   */
  method?: "POST";
  /**
   * With POST: sent as JSON. Fields in braces are filled in.
   */
  body?: {};
  form?: Form;
}
/**
 * Sent as a web form (application/x-www-form-urlencoded). Names in braces are filled in, and a part whose name has nothing is left out.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Form".
 */
export interface Form {
  [k: string]: string;
}
export interface SnmpValues {
  /**
   * With snmp: single values, by the names the function gets them by. What the device doesn't have is null.
   */
  oids: {
    [k: string]: SnmpValue;
  };
  /**
   * true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it.
   */
  mayFail?: boolean;
}
export interface SnmpValueOptions {
  /**
   * Which one.
   */
  oid: string;
  /**
   * rate: how much a counter grows in a second. The app works it out of two readings and the device's own clock. null the first time, after the device was started again, and when the counter went back.
   */
  as?: "rate";
}
export interface SnmpTable {
  /**
   * With snmp: the entry of a table, such as 1.3.6.1.2.1.2.2.1. The function gets a list with a row for each, which has `index`, a text, and the columns by their names. What the device doesn't have is null.
   */
  table: string;
  /**
   * Its columns, by name. None can be called index.
   */
  columns: {
    [k: string]: SnmpColumn;
  };
  /**
   * So many rows at most. 256 when left out.
   */
  most?: number;
  /**
   * true: the plugin goes on without its answer, which is null then. Left out: the whole ask fails with it.
   */
  mayFail?: boolean;
}
export interface SnmpColumnOptions {
  /**
   * Which one.
   */
  column: number;
  /**
   * rate: how much a counter grows in a second. The app works it out of two readings and the device's own clock. null the first time, after the device was started again, and when the counter went back.
   */
  as?: "rate";
}
export interface BearerAuth {
  /**
   * A token in the Authorization header: the id of a secret field.
   */
  bearer: string;
}
export interface BasicAuth {
  /**
   * A name and a password: the ids of a text and a secret field.
   *
   * @minItems 2
   * @maxItems 2
   */
  basic: [string, string];
}
export interface HeaderAuth {
  /**
   * Headers and what they hold, with fields in braces: { "Authorization": "PVEAPIToken={user}={key}" }.
   */
  headers: {
    [k: string]: string;
  };
}
export interface QueryAuth {
  /**
   * Words in the address and what they hold, with fields in braces: { "apikey": "{key}" }.
   */
  query: {
    [k: string]: string;
  };
}
export interface SessionAuth {
  session: SessionLogin;
}
/**
 * Signs in with a name and a password, and goes on with what the server gives for them. When the server no longer takes that, the app signs in once more.
 */
export interface SessionLogin {
  /**
   * Where the name and the password go, always by POST.
   */
  path: string;
  form?: Form;
  /**
   * The same as JSON, in place of form.
   */
  body?: {};
  /**
   * The name of the cookie that comes back. It goes along with every request.
   */
  cookie?: string;
  /**
   * In place of cookie: where the session stands in the JSON that comes back, such as data.sid. It is sent as headers or query say.
   */
  at?: string;
  /**
   * With at: headers that hold it, as {session}.
   */
  headers?: {
    [k: string]: string;
  };
  /**
   * With at: words in the address that hold it, as {session}.
   */
  query?: {
    [k: string]: string;
  };
  ended?: SessionOver;
}
/**
 * For a server that says so in an answer of 200. An answer of 401 or 403, or one that sends the app on to another page, always means it.
 */
export interface SessionOver {
  /**
   * Where a field stands in the JSON, such as error.code.
   */
  at: string;
  /**
   * The session is over when it is this, or one of these.
   */
  is:
    | (string | number | boolean)
    | [string | number | boolean]
    | [string | number | boolean, string | number | boolean]
    | [string | number | boolean, string | number | boolean, string | number | boolean]
    | [string | number | boolean, string | number | boolean, string | number | boolean, string | number | boolean]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ];
}
/**
 * A picture from the data, behind the content. The app keeps the text on it readable.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Backdrop".
 */
export interface Backdrop {
  image: ValueName;
  if?: Condition;
  /**
   * Moves slowly, or a switch or a condition for that. Stands still when the user wants less movement.
   */
  drift?: SwitchOrName | Condition;
  /**
   * How much of the picture the card covers, in per cent, or a value with that. With it Sidegrid looks at the picture, and covers more of it where the text couldn't be read. 80 when left out.
   */
  dim?: number | ValueName;
  /**
   * How much it is blurred, in px, or a value with that. 0 when left out.
   */
  blur?: number | ValueName;
  /**
   * How strong its colours are, in per cent, or a value with that: 0 is grey. 100 when left out.
   */
  color?: number | ValueName;
  /**
   * Which part stays in view where it is cut off, in per cent, or a value with that: 0 is its top or its left, 100 its bottom or its right. 50 when left out.
   */
  middle?: number | ValueName;
  /**
   * Only its colours, as a soft wash without any shape. Then blur and middle do nothing.
   */
  wash?: boolean;
}
/**
 * How full something is. The value needs a top.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Bar".
 */
export interface Bar {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  do?: ValueName;
  /**
   * What else the command needs to know.
   */
  with?: {
    [k: string]: string | number | boolean;
  };
  bar: ValueName;
  /**
   * With do. How far one press of an arrow key moves it, in the unit that is shown. With it the mouse wheel over it moves it by as much too, except in a list that scrolls. Left out: the steps the value itself says, or else the finest it is written in, and then the wheel does nothing.
   */
  step?: number | ValueName;
  /**
   * Stands instead of lies.
   */
  upright?: boolean;
  /**
   * Made of so many blocks, up to 20. The last one that is filled can be so in part. A value below 2 stands for none.
   */
  blocks?: number | ValueName;
  /**
   * Drawn as a wave of sound, for the place in a track.
   */
  wave?: boolean;
}
/**
 * A value's past as blocks, each in the colour of its level.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Blocks".
 */
export interface Blocks {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  blocks: ValueName;
  minutes?: Minutes;
  /**
   * How many blocks. 40 when left out.
   */
  count?: number;
  well?: Template;
  /**
   * Instead of the level: each block is in the colour of what held then, a condition per word. Only known from when the card is shown.
   */
  held?: {
    [k: string]: Condition;
  };
}
/**
 * How a surface looks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Box".
 */
export interface Box {
  use?: Id;
  fill?: Fill;
  line?: Line;
  /**
   * One for all, or four from the top left, clockwise.
   */
  corners?: Corner | [Corner, Corner, Corner, Corner];
  shadow?: Shadows;
  glow?: Glow;
  /**
   * The space inside: one number, or top, right, bottom and left.
   */
  pad?: number | string | [number | string, number | string, number | string, number | string];
  /**
   * How unsteadily it's drawn: 0 is steady, up to 3.
   */
  hand?: number | string;
  /**
   * In degrees, at most 3. Two numbers give each card its own.
   */
  turn?: number | string | [number, number];
  /**
   * Blurs what's behind it: 0 is not at all, up to 24.
   */
  glass?: number | string;
  /**
   * Small things on the box, under the text.
   *
   * @maxItems 24
   */
  decor?: Ornament[];
}
export interface Gradient {
  /**
   * Colours in order, each with a place in per cent if you like.
   *
   * @minItems 2
   * @maxItems 16
   */
  gradient:
    | [Color | GradientStop, Color | GradientStop]
    | [Color | GradientStop, Color | GradientStop, Color | GradientStop]
    | [Color | GradientStop, Color | GradientStop, Color | GradientStop, Color | GradientStop]
    | [Color | GradientStop, Color | GradientStop, Color | GradientStop, Color | GradientStop, Color | GradientStop]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ];
  /**
   * In degrees. 180 is downwards.
   */
  angle?: number | string;
  /**
   * A round one, and where: circle at 30% 20%.
   */
  radial?: string;
}
/**
 * One colour of a gradient, with its place.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "GradientStop".
 */
export interface GradientStop {
  color: Color;
  /**
   * Where, in per cent.
   */
  at: number | string;
}
export interface Pattern {
  /**
   * Which pattern.
   */
  pattern: "hatch" | "lines" | "columns" | "dots" | "grid" | "checks";
  color: Color;
  /**
   * From one line, dot or square to the next, in px. 8 when left out.
   */
  size?: number | string;
  /**
   * How thick a line is, or how far a dot reaches from its middle, in px. 1 when left out. checks has none.
   */
  width?: number | string;
}
export interface ImageFill {
  /**
   * A file in images/.
   */
  image: string;
  /**
   * cover fills the box, contain shows all of it, and a number repeats it as a tile that wide.
   */
  size?: ("cover" | "contain") | number;
  /**
   * 0 to 1.
   */
  alpha?: number | string;
  /**
   * Where it sits: what cover cuts off is on the other side, and tiles begin there. Left out: c, and tl for tiles.
   */
  at?: "tl" | "t" | "tr" | "l" | "c" | "r" | "bl" | "b" | "br";
}
export interface DrawingFill {
  /**
   * One of your drawings, as a tile.
   */
  drawing: string;
  /**
   * How wide a tile is. cover fills the box with one.
   */
  size?: "cover" | number | string;
  /**
   * 0 to 1.
   */
  alpha?: number | string;
  /**
   * As for an image: b keeps hills on the ground.
   */
  at?: "tl" | "t" | "tr" | "l" | "c" | "r" | "bl" | "b" | "br";
}
export interface LineStyle {
  color: LineColor;
  /**
   * How thick it is, in px. 1 when left out.
   */
  width?: number | string;
  /**
   * What kind of line. solid when left out.
   */
  style?: "solid" | "dashed" | "dotted" | "double";
  /**
   * Only on these sides. Left out: on all.
   *
   * @minItems 1
   * @maxItems 4
   */
  sides?:
    | ["top" | "right" | "bottom" | "left"]
    | ["top" | "right" | "bottom" | "left", "top" | "right" | "bottom" | "left"]
    | ["top" | "right" | "bottom" | "left", "top" | "right" | "bottom" | "left", "top" | "right" | "bottom" | "left"]
    | [
        "top" | "right" | "bottom" | "left",
        "top" | "right" | "bottom" | "left",
        "top" | "right" | "bottom" | "left",
        "top" | "right" | "bottom" | "left"
      ];
}
export interface LineGradient {
  /**
   * Colours in order, each with a place in per cent if you like.
   *
   * @minItems 2
   * @maxItems 16
   */
  gradient:
    | [Color | GradientStop, Color | GradientStop]
    | [Color | GradientStop, Color | GradientStop, Color | GradientStop]
    | [Color | GradientStop, Color | GradientStop, Color | GradientStop, Color | GradientStop]
    | [Color | GradientStop, Color | GradientStop, Color | GradientStop, Color | GradientStop, Color | GradientStop]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ]
    | [
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop,
        Color | GradientStop
      ];
  /**
   * In degrees. 180 is downwards.
   */
  angle?: number | string;
}
/**
 * A shadow outside the box, or inside it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Shadow".
 */
export interface Shadow {
  /**
   * How far to the right, in px. Below 0: to the left.
   */
  x?: number | string;
  /**
   * How far down, in px. Below 0: up.
   */
  y?: number | string;
  /**
   * How soft its edge is, in px.
   */
  blur?: number | string;
  /**
   * How much larger than the box, in px. Below 0: smaller.
   */
  spread?: number | string;
  color: Color;
  /**
   * Falls inward, for a sunken surface or a light upper edge.
   */
  inside?: boolean;
}
export interface GlowStyle {
  /**
   * How far it reaches, in px.
   */
  size: number | string;
  color: Color;
}
/**
 * Something small on a box.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Ornament".
 */
export interface Ornament {
  name?: Id;
  /**
   * Which place of the box it starts from.
   */
  at: "tl" | "t" | "tr" | "l" | "c" | "r" | "bl" | "b" | "br";
  /**
   * Inwards from that place, in px.
   */
  x?: number | string;
  /**
   * Inwards from that place, in px.
   */
  y?: number | string;
  /**
   * In px, or 50%, or 100%-20.
   */
  w?: number | string;
  /**
   * In px, or 50%, or 100%-20.
   */
  h?: number | string;
  fill?: Fill;
  line?: Line;
  /**
   * As for a box.
   */
  corners?: Corner | [Corner, Corner, Corner, Corner];
  box?: Box;
  /**
   * One of your drawings.
   */
  drawing?: string;
  /**
   * A few words. {widget} is the card's name.
   */
  text?: string;
  /**
   * A name from fonts, or mono.
   */
  font?: string;
  /**
   * Of the text, in px.
   */
  size?: number | string;
  color?: Color;
  /**
   * Between the letters, in em.
   */
  spacing?: number | string;
  /**
   * In degrees.
   */
  turn?: number | string;
  /**
   * 0 to 1.
   */
  alpha?: number | string;
  /**
   * Hidden on boxes smaller than this: width, height.
   *
   * @minItems 2
   * @maxItems 2
   */
  min?: [number, number];
  /**
   * Cut off at the edge of the box it lies on, round corners and cut ones too.
   */
  clip?: boolean;
  /**
   * Stays where the text of a card reaches it, on a small card too. It lies under the text.
   */
  keep?: boolean;
}
/**
 * A key for touch.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Button".
 */
export interface Button {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  tap: Actions;
  hold?: Actions;
  button: Template;
  icon?: Icon;
}
/**
 * A widget on a page: where it lies, and what was chosen for it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Card".
 */
export interface Card {
  id: Id;
  widget: PartName;
  /**
   * Column, row, columns, rows. The first column and row are 0.
   *
   * @minItems 4
   * @maxItems 4
   */
  at: [number, number, number, number];
  /**
   * Which of your connections it shows. Never in a package: the app asks.
   */
  connection?: string;
  /**
   * For a widget that can show several: which, or all.
   */
  connections?: "all" | [string, ...string[]];
  /**
   * The widget's settings, where they differ from its defaults.
   */
  settings?: {};
  layout?: Id;
  /**
   * Another title. Empty for none.
   */
  title?: string;
  icon?: AnyIcon;
  /**
   * Colours for this card, by role.
   */
  colors?: {
    [k: string]: FreeColor;
  };
  /**
   * theme as the theme draws it, plain without its lines and ornaments, none without a surface.
   */
  surface?: "theme" | "plain" | "none";
  /**
   * How solid the card is, in per cent, within what the theme allows.
   */
  opacity?: number;
  look?: CardLook;
  backdrop?: CardBackdrop;
  /**
   * Larger or smaller than the app would make it. Larger only as far as it has room: nothing goes for it, and no text gets smaller or is cut. What is drawn beside the text, such as a gauge or a bar, can get smaller. A card that is full stays as it is.
   */
  scale?: number;
  /**
   * Changes to single values, by name.
   */
  values?: {
    [k: string]: ValueChange;
  };
  /**
   * Optional parts that aren't shown, by id.
   */
  hide?: Id[];
  /**
   * For lists with more than there's room for.
   */
  overflow?: "more" | "turn" | "scroll" | "cut";
  /**
   * The widget's own rules, by id: false switches one off.
   */
  opens?: {
    [k: string]: boolean;
  };
  tap?: Actions;
  hold?: Actions;
  swipe?: Swipe;
  /**
   * false: no effects on this card.
   */
  effects?: boolean;
  when?: Condition;
  /**
   * With when: while it isn't shown, the cards beside it take its place, where they are together as long as it is. Left out: its place stays empty.
   */
  closes?: boolean;
  /**
   * Not shown, but kept.
   */
  off?: boolean;
  /**
   * Can't be moved in the studio by accident.
   */
  locked?: boolean;
}
/**
 * How this card is shaped, and how its graphs and bars are drawn. What is left out is as the theme has it. A widget that says itself how something is drawn goes before this. What a theme shows when something is wrong stays.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "CardLook".
 */
export interface CardLook {
  /**
   * How graphs over time are drawn: a line, with or without what is under it (area, line), in steps, as columns (bars), as dots, as if drawn by hand, or as columns of short pieces (segments). The chart of a list, such as that of a forecast, keeps its lines.
   */
  graph?: "area" | "line" | "steps" | "bars" | "dots" | "hand" | "segments";
  /**
   * How bars are drawn: solid is one piece, cells is many small blocks, the theme's own where it has some.
   */
  bar?: "solid" | "cells";
  /**
   * How thick bars are against the usual: 0.5 is half as thick.
   */
  thick?: number;
  /**
   * How round its corners are, in px, or pill for as round as they can be. It does nothing in a theme that draws the corners itself: one with cut corners, corner pieces or a frame.
   */
  corners?: number | "pill";
  /**
   * The room between its edge and what is on it, in px. A side on which the theme has more keeps as much more. A small card takes less, and round corners take what they need.
   */
  pad?: number;
  /**
   * How wide the line round it is, in px. 0 for none. It does nothing in a theme that draws a frame.
   */
  edge?: number;
  /**
   * How much what is behind it is blurred, in px. 0 for not at all, also where the theme does it. It is seen on a card that isn't solid, by its `opacity` or in its theme. A solid card has none, nor does one without a surface, or any on a display where blur is off.
   */
  blur?: number;
  glow?: SoundGlow;
  numberGlow?: SoundGlow;
}
/**
 * The picture behind the card. Without picture it is about the widget's own.
 */
export interface CardBackdrop {
  picture?: Picture;
  /**
   * How much of the picture the card covers, in per cent. 80 when left out.
   */
  dim?: number;
  /**
   * In px.
   */
  blur?: number;
  /**
   * The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.
   *
   * @minItems 2
   * @maxItems 2
   */
  middle?: [number, number];
}
/**
 * How one value is shown on one card, when it differs from what the value says itself.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ValueChange".
 */
export interface ValueChange {
  /**
   * Another name.
   */
  label?: string;
  /**
   * Another unit, as text.
   */
  unit?: string;
  /**
   * Multiplied by this first.
   */
  times?: number;
  /**
   * How many digits stand after the point.
   */
  decimals?: number;
  /**
   * Where its scale begins.
   */
  min?: number;
  /**
   * Where its scale ends.
   */
  max?: number;
  levels?: Levels;
}
/**
 * What a finger does that swipes across. One that begins here never turns the display's page, also when nothing is said for its way. A tap on a key in it is still a tap.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Swipe".
 */
export interface Swipe {
  left?: Actions;
  right?: Actions;
  if?: Condition;
}
/**
 * A graph of a list with times, such as a forecast or a price.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Chart".
 */
export interface Chart {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  chart: ValueName;
  at: Id;
  /**
   * The fields drawn as lines.
   *
   * @minItems 1
   * @maxItems 6
   */
  of: [Id] | [Id, Id] | [Id, Id, Id] | [Id, Id, Id, Id] | [Id, Id, Id, Id, Id] | [Id, Id, Id, Id, Id, Id];
  bars?: Id;
  icons?: Id;
  shade?: Id;
  /**
   * Names for a legend.
   *
   * @maxItems 6
   */
  names?:
    | []
    | [Template]
    | [Template, Template]
    | [Template, Template, Template]
    | [Template, Template, Template, Template]
    | [Template, Template, Template, Template, Template]
    | [Template, Template, Template, Template, Template, Template];
  /**
   * The colour of each line, in the same order.
   *
   * @maxItems 6
   */
  roles?:
    | []
    | [SeriesRole]
    | [SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole, SeriesRole, SeriesRole];
  /**
   * Shows the scale.
   */
  axis?: boolean;
  /**
   * log when small and large values have to show together.
   */
  scale?: "even" | "log";
}
/**
 * One of several.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ChoiceField".
 */
export interface ChoiceField {
  /**
   * Which kind of field.
   */
  type: "choice";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  /**
   * The value that is chosen until somebody changes it.
   */
  default: string;
  /**
   * What there is to choose from.
   *
   * @minItems 2
   * @maxItems 60
   */
  options: [FieldOption, FieldOption, ...FieldOption[]];
}
export interface FieldOption {
  /**
   * What the plugin gets.
   */
  value: string;
  /**
   * The name people see.
   */
  title: string;
}
/**
 * One of several, or several with many. Either written here, or taken from a list.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ChoiceSetting".
 */
export interface ChoiceSetting {
  /**
   * Which kind of setting.
   */
  type: "choice";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * What is chosen until somebody changes it.
   */
  default: (string | number) | (string | number)[];
  /**
   * What there is to choose from.
   *
   * @minItems 2
   * @maxItems 100
   */
  options?: [SettingOption, SettingOption, ...SettingOption[]];
  from?: ValueName;
  /**
   * Adds Auto, which lets Sidegrid choose. With true its value is "auto". With from it can name a value that holds the key of a row, such as gpu.id: Auto is then that row, and so is a chosen row that is gone. The setting then reads as that row's key, never as "auto".
   */
  auto?: boolean | ValueName;
  /**
   * A chosen row that is gone stays chosen, for a choice whose auto names a value: nothing is read for it then, and set.<id>.auto is false. Without this it is Auto.
   */
  stays?: boolean;
  /**
   * Several may be chosen.
   */
  many?: boolean;
  /**
   * With many: no more than so many can be chosen.
   */
  most?: number;
  says?: ValueName;
}
export interface SettingOption {
  /**
   * What the setting is when this is chosen.
   */
  value: string | number;
  /**
   * The name people see.
   */
  title: string;
}
/**
 * A clock face with hands.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Clock".
 */
export interface Clock {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  clock: ValueName;
  showSeconds?: SwitchOrName;
  zone?: Template;
}
/**
 * Elements below each other.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Col".
 */
export interface Col {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  /**
   * The space between them.
   */
  gap?: number;
  /**
   * Across the direction they lie in.
   */
  align?: "start" | "center" | "end";
  /**
   * Along the direction they lie in.
   */
  justify?: "start" | "center" | "end" | "between";
  /**
   * A surface of its own. plain shows it only while it has a state, such as today in a month. A value that holds another word than these is no surface.
   */
  box?: ("tile" | "plain") | ValueName;
  tile?: TileLook;
  tint?: ValueName;
  backdrop?: Backdrop;
  tap?: Actions;
  hold?: Actions;
  /**
   * The elements, from the top.
   *
   * @minItems 1
   */
  col: [Element, ...Element[]];
  swipe?: Swipe;
}
/**
 * How a tile differs from the theme's. What is left out, or a value that holds another word, is as the theme has it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "TileLook".
 */
export interface TileLook {
  /**
   * The line round it, and the room inside that. With none a picture reaches to its edge.
   */
  frame?: ("none" | "thin" | "thick") | ValueName;
  /**
   * In px, or pill for as round as they can be. A picture on it has them too.
   */
  corners?: number | "pill" | ValueName;
  /**
   * A shine over it and what is on it.
   */
  gloss?: ("soft" | "strong") | ValueName;
  /**
   * What a touch looks like: it gets smaller (dip), lights up in the accent (glow), or nothing.
   */
  press?: ("dip" | "glow" | "none") | ValueName;
}
/**
 * Elements side by side.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Row".
 */
export interface Row {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  /**
   * The space between them.
   */
  gap?: number;
  /**
   * Across the direction they lie in.
   */
  align?: "start" | "center" | "end";
  /**
   * Along the direction they lie in.
   */
  justify?: "start" | "center" | "end" | "between";
  /**
   * A surface of its own. plain shows it only while it has a state, such as today in a month. A value that holds another word than these is no surface.
   */
  box?: ("tile" | "plain") | ValueName;
  tile?: TileLook;
  tint?: ValueName;
  backdrop?: Backdrop;
  tap?: Actions;
  hold?: Actions;
  /**
   * The elements, from the left.
   *
   * @minItems 1
   */
  row: [Element, ...Element[]];
  swipe?: Swipe;
}
/**
 * The title line of a widget.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Heading".
 */
export interface Heading {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  heading: Template;
  icon?: Icon;
  note?: Template;
}
/**
 * A line of text.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Text".
 */
export interface Text {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  text: Template;
  /**
   * What kind of text it is. A label is quieter, a chip has a surface.
   */
  style?: "text" | "title" | "label" | "chip";
  tint?: ValueName;
  /**
   * How many lines it may take.
   */
  lines?: number;
  zone?: Template;
  blink?: SwitchOrName;
  /**
   * Where it stands.
   */
  align?: "start" | "center" | "end";
}
/**
 * A value with its unit.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Number".
 */
export interface Number {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  number: ValueName;
  /**
   * Without the unit.
   */
  bare?: boolean;
  change?: Minutes;
  /**
   * Instead of the value: for how long it was above this in the last 24 hours, in the unit of the value. Times without a reading don't count. The value has to keep its history, and without any reading this is empty.
   */
  above?: number | ValueName;
  /**
   * For how loud something is now, in dB, such as the peak of a channel: it is written three times a second, as the loudest since the last time and in whole dB, and says Quiet when nothing was heard for a second. With the state off it says Muted.
   */
  live?: boolean;
  dragged?: ValueName;
  /**
   * Where it stands.
   */
  align?: "start" | "center" | "end";
}
/**
 * A value with its name on the same line.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Stat".
 */
export interface Stat {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  stat: ValueName;
  label?: Template;
  icon?: Icon;
  zone?: Template;
  /**
   * The name above the value.
   */
  over?: boolean;
}
/**
 * An icon by itself.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Symbol".
 */
export interface Symbol {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  symbol: Icon;
  fill?: ValueName;
  /**
   * Turns it: a speed in rpm, or a value that is on.
   */
  spin?: number | ValueName;
  /**
   * The mark of a service in the place of the icon, as the service wants it: black or white, with room round it. No theme redraws it.
   */
  logo?: "spotify";
}
/**
 * A light for a state.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Lamp".
 */
export interface Lamp {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  lamp: ValueName;
  letters?: Template;
  picture?: ValueName;
}
/**
 * The theme's gauge. The value needs a top.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Gauge".
 */
export interface Gauge {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  gauge: ValueName;
  label?: Template;
  icon?: Icon;
}
/**
 * Up to four values as rings inside each other, the first outermost. Each needs a top.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Rings".
 */
export interface Rings {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  /**
   * The values. A setting that is left empty is no ring.
   *
   * @minItems 1
   * @maxItems 4
   */
  rings:
    | [ValueName]
    | [ValueName, ValueName]
    | [ValueName, ValueName, ValueName]
    | [ValueName, ValueName, ValueName, ValueName];
  middle?: Element;
  /**
   * The colour of each ring, in the same order.
   *
   * @maxItems 4
   */
  roles?:
    | []
    | [SeriesRole]
    | [SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole];
  /**
   * When each ring is there, in the same order: true, or a condition. The others have the room of one that isn't.
   *
   * @maxItems 4
   */
  when?:
    | []
    | [true | Condition]
    | [true | Condition, true | Condition]
    | [true | Condition, true | Condition, true | Condition]
    | [true | Condition, true | Condition, true | Condition, true | Condition];
}
/**
 * A stretch on a common scale, such as a day's lowest and highest temperature.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Range".
 */
export interface Range {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  /**
   * From and to.
   *
   * @minItems 2
   * @maxItems 2
   */
  range: [ValueName, ValueName];
  /**
   * The lowest and highest of the whole scale. Left out: the scale of the values themselves, and where that has no top a little more than the highest of them.
   *
   * @minItems 2
   * @maxItems 2
   */
  within?: [ValueName, ValueName];
  mark?: ValueName;
}
/**
 * How loud something is, left and right, live.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Meter".
 */
export interface Meter {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  meter: ValueName;
  /**
   * Stands instead of lies.
   */
  upright?: boolean;
  /**
   * Where it begins, in dB. -60 when left out. Below that, down to -120, is for a meter whose source hears so little, as the sound devices of this PC do: the meters of Wave Link end at -60.
   */
  min?: number | ValueName;
  /**
   * Where it ends, in dB. 0 when left out, which is as loud as sound gets.
   */
  max?: number | ValueName;
  levels?: SoundLevels;
  /**
   * How it follows the sound. instant shows each reading as it comes, and is what it does when this is left out. quick is up at once and down slowly, as on a mixer. smooth is slow both ways, as an old meter with a needle.
   */
  response?: ("instant" | "quick" | "smooth") | ValueName;
  /**
   * How its dB are spread. even has the same room for each, and is what it does when this is left out. console has more room near 0 dB, where it matters, as on a mixer.
   */
  curve?: ("even" | "console") | ValueName;
  /**
   * How many seconds a line stays where it was loudest, before it falls. 0 or left out: no line.
   */
  linger?: number | ValueName;
  axis?: SwitchOrName;
  /**
   * For an upright one: 58 is its usual width, 116 is twice that. At most as wide as its place.
   */
  wide?: number | ValueName;
  look?: MeterLook;
}
/**
 * From how many dB on it is amber, and red.
 */
export interface SoundLevels {
  /**
   * Amber from here on.
   */
  warning?: number | ValueName;
  /**
   * Red from here on.
   */
  danger?: number | ValueName;
}
/**
 * How a meter is drawn on this widget. What is left out is as the theme has its bars, and so is a word that isn't known, such as theme. What a style has no use for does nothing.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "MeterLook".
 */
export interface MeterLook {
  /**
   * How it is drawn. bars are two bars. segments are made of cells that are lit or not, the theme's own where its bars have some. needle has a dial for each side, and ring one ring in the other, the left one outside. mirror goes both ways from the middle, left and right. scroll is how loud it was in the last seconds, and runs to the left.
   */
  style?: ("bars" | "segments" | "needle" | "ring" | "mirror" | "scroll") | ValueName;
  /**
   * How many cells segments has, and mirror on each side. 0 or left out: as many as there is room for.
   */
  cells?: number | ValueName;
  /**
   * Colours that lie still along the whole of it, so that louder sound reaches further into them. one is the colour of what stands out all the way, levels goes from the theme's ok to warning and danger, ramp has what stands out, series-2 and series-3, and the others have colours of their own. Left out, it changes colour at its levels.
   */
  coloring?: ("one" | "levels" | "ramp" | "thermal" | "viridis" | "magma" | "ice" | "synth" | "mono") | ValueName;
  sides?: SwitchOrName;
  readings?: SwitchOrName;
  clip?: SwitchOrName;
}
/**
 * Sound by pitch, live, in the theme's own style.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Spectrum".
 */
export interface Spectrum {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  spectrum: ValueName;
  /**
   * How many bars it has. 0 or left out: as many as there is room for. The sound has 32 pitches, and more bars than that are filled in between them.
   */
  bands?: number | ValueName;
  /**
   * Where a bar begins, in dB. -70 when left out, and nothing says less.
   */
  min?: number | ValueName;
  /**
   * Where a bar is full, in dB. 0 when left out, which is as loud as sound gets.
   */
  max?: number | ValueName;
  /**
   * Lifts high pitches and lowers deep ones, by so many dB for each octave from 1 kHz. Music looks even with 3. 0 when left out.
   */
  tilt?: number | ValueName;
  /**
   * How many seconds a bar takes for most of its way up. 0 when left out: at once.
   */
  rise?: number | ValueName;
  /**
   * How many seconds a bar takes for most of its way down. 0 when left out: at once.
   */
  fall?: number | ValueName;
  /**
   * How many seconds a mark stays where a bar was highest, before it falls. 0: no marks. A switch stands for 1 and 0. Left out, the theme decides.
   */
  linger?: number | ValueName;
  boost?: SwitchOrName;
  /**
   * Makes every bar so many times as high, after boost. 1 when left out.
   */
  gain?: number | ValueName;
  look?: SpectrumLook;
  axis?: SwitchOrName;
}
/**
 * How a spectrum is drawn on this widget. What is left out is as the theme has it, and so is a word that isn't known, such as theme. What a style has no use for does nothing.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SpectrumLook".
 */
export interface SpectrumLook {
  /**
   * How it is drawn.
   */
  style?: SoundStyle | ValueName;
  /**
   * The ends of bars and spokes.
   */
  ends?: SoundEnds | ValueName;
  smooth?: SwitchOrName;
  /**
   * The room between two bars, as a share of a bar's place. It goes before the theme's gap.
   */
  space?: ("none" | "narrow" | "medium" | "wide") | ValueName;
  /**
   * How thick the line of line and wave is.
   */
  line?: SoundLine | ValueName;
  /**
   * Where bars, segments, dots, line and mirror grow from. foot when left out. From the left they lie, with the low pitches on top.
   */
  from?: ("foot" | "top" | "left") | ValueName;
  /**
   * What it is coloured in.
   */
  coloring?: SoundColoring | ValueName;
  /**
   * The colour of the marks where it was loudest. As the bars when left out.
   */
  marks?: ColorRole | ValueName;
  /**
   * Light round what is drawn.
   */
  glow?: SoundGlow | ValueName;
  /**
   * How solid it is, in per cent. 100 when left out.
   */
  opacity?: number | ValueName;
  /**
   * How high a bar is at least, in per cent, so that silence is seen too. 0 when left out.
   */
  rest?: number | ValueName;
  /**
   * How wide its two ends fade out, in px. 0 when left out.
   */
  fade?: number | ValueName;
  /**
   * As high as an icon of that size, and in a row as wide as that: for a few bars beside a text. Left out, it takes the room there is.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
}
/**
 * A graph of values that keep their history.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Trend".
 */
export interface Trend {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  /**
   * One value, or up to six.
   */
  trend:
    | ValueName
    | [ValueName]
    | [ValueName, ValueName]
    | [ValueName, ValueName, ValueName]
    | [ValueName, ValueName, ValueName, ValueName]
    | [ValueName, ValueName, ValueName, ValueName, ValueName]
    | [ValueName, ValueName, ValueName, ValueName, ValueName, ValueName];
  minutes?: Minutes;
  /**
   * Names for a legend, in the same order.
   *
   * @maxItems 6
   */
  names?:
    | []
    | [Template]
    | [Template, Template]
    | [Template, Template, Template]
    | [Template, Template, Template, Template]
    | [Template, Template, Template, Template, Template]
    | [Template, Template, Template, Template, Template, Template];
  /**
   * Shows the scale.
   */
  axis?: boolean;
  /**
   * The colour of each line, in order; state is ignored.
   *
   * @maxItems 6
   */
  roles?:
    | []
    | [SeriesRole]
    | [SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole, SeriesRole]
    | [SeriesRole, SeriesRole, SeriesRole, SeriesRole, SeriesRole, SeriesRole];
  /**
   * log when small and large values have to show together.
   */
  scale?: "even" | "log";
  /**
   * Level lines, such as 60 and 144 Hz.
   *
   * @minItems 1
   * @maxItems 4
   */
  lines?:
    | [TrendLine]
    | [TrendLine, TrendLine]
    | [TrendLine, TrendLine, TrendLine]
    | [TrendLine, TrendLine, TrendLine, TrendLine];
  mirror?: SwitchOrName;
}
/**
 * A level line across a graph.
 */
export interface TrendLine {
  /**
   * Where it lies: a number in the unit of the first value, or a value. The scale reaches up to it, also above max. One at the very bottom or below isn't drawn.
   */
  at: number | ValueName;
  /**
   * Its colour. dim when left out.
   */
  role?: "dim" | "lit" | "ok" | "info" | "warning" | "danger";
}
/**
 * A field of colour, one for each item of a list, such as days or cores.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Heat".
 */
export interface Heat {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  heat: ValueName;
  of: Id;
  /**
   * How many rows.
   */
  rows?: number;
  /**
   * Every place is a square.
   */
  square?: boolean;
  /**
   * A scale of several colours from weak to strong, the same ones a spectrum can have, instead of one colour and that of its level. Left out, and with a word that isn't known, such as theme, it is as the theme has it.
   */
  ramp?: ("thermal" | "viridis" | "magma" | "ice" | "synth" | "mono") | ValueName;
}
/**
 * How a whole is shared out over a list.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Share".
 */
export interface Share {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  share: ValueName;
  of: Id;
}
/**
 * A dot in the colour share uses for an item, or in a colour from the data.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Swatch".
 */
export interface Swatch {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  swatch: ValueName;
}
/**
 * The same element for each item of a list.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Repeat".
 */
export interface Repeat {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  where?: Condition;
  /**
   * The field to sort by, such as item.name. A minus in front turns it round: -item.temp. Or a choice setting whose values are such fields: set.order. An empty one keeps the order they come in.
   */
  sort?: string;
  /**
   * At most this many. Left out, or from a setting: no more than 100 are drawn.
   */
  limit?: number | ValueName;
  /**
   * What happens to the ones there's no room for: say how many (more), show them in turn, scroll, or leave them out. With cut and across all, whole items go before parts of one. A card can choose another. more when left out.
   */
  overflow?: "more" | "turn" | "scroll" | "cut";
  /**
   * With turn: seconds until the next ones.
   */
  every?: number;
  empty?: Template;
  repeat: ValueName;
  as: Element;
  /**
   * How many side by side. auto fits as many as wide allows, all puts them on one line. Left out, they lie below each other.
   */
  across?: number | ("auto" | "all") | ValueName;
  /**
   * With across auto: each stays as wide as in a full row, also when there are too few to fill one.
   */
  even?: boolean;
  /**
   * Shares all the height there is.
   */
  fill?: boolean;
  /**
   * With fill: the first part of each item, such as a ring, is as high as that of those beside it, and what follows begins on the same line. as is a column of two parts then, or of such a column for each kind of item. A column with one part has the room of both.
   */
  aligned?: boolean;
  /**
   * The space between them.
   */
  gap?: number | ValueName;
  foot?: SwitchOrName;
  /**
   * With auto or all: how wide each is at least, in px.
   */
  wide?: number | ValueName;
  along?: Id;
  /**
   * Level lines through items on one line (across is all), such as what 60 frames a second takes. It needs along.
   *
   * @minItems 1
   * @maxItems 4
   */
  lines?:
    | [RepeatLine]
    | [RepeatLine, RepeatLine]
    | [RepeatLine, RepeatLine, RepeatLine]
    | [RepeatLine, RepeatLine, RepeatLine, RepeatLine];
}
/**
 * A level line across items that lie side by side.
 */
export interface RepeatLine {
  /**
   * Where it lies, on the scale of along: a number, or a value. One before the first item or that isn't known isn't drawn, and one after the last lies at the end.
   */
  at: number | ValueName;
  /**
   * It lies at this divided by at. With 1000 a frame rate lies at the milliseconds of its frames.
   */
  per?: number;
  label?: Template;
  /**
   * Its colour. dim when left out.
   */
  role?: "dim" | "lit" | "ok" | "info" | "warning" | "danger";
  if?: Condition;
}
/**
 * Rows that line up.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Table".
 */
export interface Table {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  where?: Condition;
  /**
   * The field to sort by, such as item.name. A minus in front turns it round: -item.temp. Or a choice setting whose values are such fields: set.order. An empty one keeps the order they come in.
   */
  sort?: string;
  /**
   * At most this many. Left out, or from a setting: no more than 100 are drawn.
   */
  limit?: number | ValueName;
  /**
   * What happens to the ones there's no room for: say how many (more), show them in turn, scroll, or leave them out. With cut and across all, whole items go before parts of one. A card can choose another. more when left out.
   */
  overflow?: "more" | "turn" | "scroll" | "cut";
  /**
   * With turn: seconds until the next ones.
   */
  every?: number;
  empty?: Template;
  tap?: Actions;
  hold?: Actions;
  table: ValueName;
  /**
   * From the left.
   *
   * @minItems 1
   * @maxItems 16
   */
  columns:
    | [Column]
    | [Column, Column]
    | [Column, Column, Column]
    | [Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column]
    | [Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column, Column]
    | [
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column
      ]
    | [
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column,
        Column
      ];
}
/**
 * One column of a table.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Column".
 */
export interface Column {
  id?: Id;
  /**
   * What this column is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  cell: Element;
  head?: Template;
  /**
   * Where the content stands.
   */
  align?: "start" | "center" | "end";
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * Its share of the room that is left. Left out, it's as wide as what stands in it.
   */
  grow?: number;
}
/**
 * Things that last, on a time scale with a line for now. Those that overlap get a lane each.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Timeline".
 */
export interface Timeline {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  timeline: ValueName;
  at: Id;
  to: Id;
  lane?: Id;
  /**
   * The whole day, or hours before and after now, such as [-1, 8] or [-1, "set.hours"].
   */
  span?: "day" | [number | ValueName, number | ValueName];
  /**
   * The time goes down instead of to the right.
   */
  upright?: boolean;
  where?: Condition;
  as?: Element;
  behind?: TimelineBehind;
  empty?: Template;
}
/**
 * Another list with times, faint behind the blocks, such as a forecast.
 */
export interface TimelineBehind {
  list: ValueName;
  at: Id;
  line: Id;
  bars?: Id;
  if?: Condition;
}
/**
 * A compass. Its arrow points where the wind blows.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Compass".
 */
export interface Compass {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  compass: ValueName;
}
/**
 * The path of the sun, and where it is now.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Sunpath".
 */
export interface Sunpath {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * Sunrise and sunset.
   *
   * @minItems 2
   * @maxItems 2
   */
  sunpath: [ValueName, ValueName];
  stays?: ValueName;
}
/**
 * A picture.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Image".
 */
export interface Image {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  image: ValueName;
  letters?: Template;
  /**
   * With letters: all of the name instead of its first letters.
   */
  whole?: boolean;
  tint?: ValueName;
  /**
   * As wide as its place, and as high as its ratio makes it, instead of as high as there is room. For covers in a list that scrolls.
   */
  across?: boolean;
  /**
   * plain, in the theme's frame for covers or portraits, or round as a disc. record is a black record with the picture on its label, and an arm that lies on it while it turns. artwork shows all of a cover just as it is: without the theme's frame, with small corners, and without the theme's effects on its card.
   */
  style?: "plain" | "cover" | "avatar" | "disc" | "record" | "artwork";
  /**
   * contain shows all of it, cover fills the space.
   */
  fit?: "contain" | "cover";
  /**
   * Width to height, such as 16/9.
   */
  ratio?: string;
  /**
   * Where it stands.
   */
  align?: "start" | "center" | "end";
  /**
   * Turns it: a speed in rpm, or a value that is on.
   */
  spin?: number | ValueName;
}
/**
 * A camera or a clip that a value of a plugin names: MP4, WebM, or a stream of pictures (MJPEG). It starts without sound, and stops while nobody sees it. A page plays four at a time.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Video".
 */
export interface Video {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  video: ValueName;
  still?: ValueName;
  /**
   * A touch turns the sound on.
   */
  sound?: boolean;
  /**
   * contain shows all of it, cover fills the space.
   */
  fit?: "contain" | "cover";
}
/**
 * A web page in a closed frame. Its scripts and forms work, but it has no sign-in of yours, no camera, microphone or sound of its own, opens no window and can't reach the page around it. Only https, or an address on your own network that is listed in settings.json under network.pages. Of what this PC knows nothing can be in the address, only what the user types or chooses in a setting. A link to a video on YouTube shows the video alone, which can fill the display. Some sites refuse to be shown in a frame.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Web".
 */
export interface Web {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  web: Template;
  /**
   * Loads the page again after so many minutes: a number or a setting. 0 or left out: never.
   */
  minutes?: number | ValueName;
  /**
   * A button on it that has the card fill the display, or a setting that says so. The page isn't loaded again for it, and gets no more rights. Left out: false.
   */
  full?: boolean | ValueName;
  /**
   * A button on it that loads the page again, or a setting that says so. With keep it is the page that is open there, otherwise the address of the card. Left out: false.
   */
  reload?: boolean | ValueName;
  /**
   * After so many minutes the card goes back by itself: a number or a setting. A touch on the page itself can't be seen, so it doesn't count. 0 or left out: never.
   */
  fullMinutes?: number | ValueName;
  /**
   * Keeps the user signed in to the site: true, or a setting that says so. Only Sidegrid's own Web page widget may have it, and only for sites in settings.json under safety.sites. It is shown in a display window of the app on this PC and nowhere else. Left out: false.
   */
  keep?: boolean | ValueName;
  sees?: ValueName;
  agent?: ValueName;
  /**
   * With keep: the site goes on while nobody sees it, such as one with music: true, or a setting that says so. Only Sidegrid's own Web page widget may have it. Left out: false, and it is closed after 5 minutes.
   */
  runs?: boolean | ValueName;
  /**
   * How large the page is drawn, in percent: a number or a setting. A video has its own size. Left out: 100.
   */
  zoom?: number | ValueName;
}
/**
 * A slider that sends a command.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Fader".
 */
export interface Fader {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
  format?: ValueFormat;
  do: ValueName;
  /**
   * What else the command needs to know.
   */
  with?: {
    [k: string]: string | number | boolean;
  };
  fader: ValueName;
  label?: Template;
  look?: FaderLook;
  /**
   * How far one press of an arrow key moves it, in the unit that is shown. With it the mouse wheel over it moves it by as much too, except in a list that scrolls. Left out: the steps the value itself says, or else the finest it is written in, and then the wheel does nothing.
   */
  step?: number | ValueName;
  axis?: SwitchOrName;
}
/**
 * How a fader is drawn on this widget. What is left out is as the theme has it, and so is a word that isn't known, such as theme.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "FaderLook".
 */
export interface FaderLook {
  /**
   * round has a round knob and cap a flat one, as on a mixer. segments has no knob: it is a column of cells that are lit up to the value, the theme's own where its bars have some. fill is a field as wide as there is room, filled up to the value. dial is round: a finger turns it along its ring from where it is, and a tap on it does nothing.
   */
  style?: ("round" | "cap" | "segments" | "fill" | "dial") | ValueName;
  hollow?: SwitchOrName;
  number?: SwitchOrName;
  /**
   * warmth shows the colours of white light along the whole of it, from the lowest to the highest the value can be: for a value in kelvin, with min and max as the lamp has them. Where no style is said, it has a round knob.
   */
  track?: "warmth" | ValueName;
}
/**
 * A switch that sends a command.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Toggle".
 */
export interface Toggle {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
  do: ValueName;
  /**
   * What else the command needs to know.
   */
  with?: {
    [k: string]: string | number | boolean;
  };
  toggle: ValueName;
  label?: Template;
}
/**
 * A thin line between two elements.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Divider".
 */
export interface Divider {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  /**
   * Always true.
   */
  divider: true;
}
/**
 * Something the widget's script draws. Only in a widget with a script.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Draw".
 */
export interface Draw {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  draw: Id;
}
/**
 * A shared part of your own, by its name. Only in widgets of your own: a file that is shared holds what is in it instead.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "PieceElement".
 */
export interface PieceElement {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
  piece: Id;
  /**
   * What differs here, by the ids of its takes. A value can also be one of this widget: item.load, set.which.
   */
  with?: {
    [k: string]: string;
  };
}
export interface Mix {
  /**
   * A role, or #rrggbb.
   */
  from: string;
  /**
   * A role, or #rrggbb.
   */
  toward: string;
  /**
   * How far, in per cent.
   */
  by: number;
}
/**
 * Every colour of a theme, by role. Your own names start with my-.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Colors".
 */
export interface Colors {
  [k: string]: ColorSource;
}
/**
 * Something a plugin or Sidegrid can do.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Command".
 */
export interface Command1 {
  /**
   * What it does, as on a key.
   */
  title: string;
  /**
   * A sentence more.
   */
  about?: string;
  /**
   * What it needs to know.
   */
  with?: {
    [k: string]: CommandParameter;
  };
  /**
   * Has to be held, or touched twice. A widget can't leave that out.
   */
  confirm?: "hold" | "twice";
  /**
   * With confirm twice: what is said after the first touch, instead of Tap again to confirm. A name from with in braces is what this touch gives, as in Stop {scene}? · {reason}. Of parts with · between them, one that comes out empty is left out.
   */
  ask?: string;
  /**
   * What is said once it is done, when that is less than it seems, such as Clip started.
   */
  tells?: string;
}
export interface Parameter {
  /**
   * What it takes.
   */
  type: "text" | "number" | "bool";
  /**
   * true: the command isn't sent without it. false: it does without. Left out: the same as false, and the checker asks about it when send uses it.
   */
  required?: boolean;
  /**
   * What the text holds. color: one color, such as #ff8800. It stays when a layout is shared, where other text is taken out. This is for Sidegrid's own commands: in a package it changes nothing, and versions of Sidegrid that don't know it refuse the package.
   */
  is?: "color";
  /**
   * What it is.
   */
  about?: string;
}
/**
 * Something the user adds: a server, an account or a place. The plugin runs once for each.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Connection".
 */
export interface Connection {
  id: Id;
  /**
   * What it is, such as Proxmox server.
   */
  title: string;
  /**
   * A sentence more.
   */
  about?: string;
  /**
   * yours: the user types where it is, on their own network. Or a fixed https address.
   */
  address: "yours" | string;
  /**
   * With yours: what an address looks like.
   */
  example?: string;
  /**
   * With yours: how the device is asked, when not over the web. snmp: a NAS, a switch, a router or a UPS, which can only be read. The app asks for the version, the user and the passwords itself, so there is no auth.
   */
  speaks?: "snmp";
  auth?: Auth;
  /**
   * What else the user fills in. Secrets are only used for signing in.
   *
   * @maxItems 20
   */
  fields?:
    | []
    | [ConnectionField]
    | [ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ];
  rate?: RequestLimit;
  /**
   * How to get the key or turn it on, step by step.
   *
   * @maxItems 12
   */
  setup?:
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string];
  /**
   * A page that explains more.
   */
  help?: string;
}
/**
 * Text.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "TextField".
 */
export interface TextField {
  /**
   * Which kind of field.
   */
  type: "text";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  /**
   * What it is until somebody changes it.
   */
  default?: string;
  /**
   * Has to be filled in.
   */
  required?: boolean;
}
/**
 * A key or a password. Kept sealed on this PC, and never given to the plugin's code.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SecretField".
 */
export interface SecretField {
  /**
   * Which kind of field.
   */
  type: "secret";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  /**
   * Has to be filled in.
   */
  required?: boolean;
}
/**
 * A number.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "NumberField".
 */
export interface NumberField {
  /**
   * Which kind of field.
   */
  type: "number";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  /**
   * What it is until somebody changes it.
   */
  default?: number;
  /**
   * The lowest it can be.
   */
  min?: number;
  /**
   * The highest it can be.
   */
  max?: number;
  unit?: Unit;
}
/**
 * On or off.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SwitchField".
 */
export interface SwitchField {
  /**
   * Which kind of field.
   */
  type: "switch";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  /**
   * Whether it is on until somebody changes it.
   */
  default: boolean;
}
/**
 * Several words, such as the symbols of a watchlist.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WordsField".
 */
export interface WordsField {
  /**
   * Which kind of field.
   */
  type: "words";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  /**
   * Which words are there until somebody changes them.
   */
  default?: string[];
  /**
   * At most this many.
   */
  max?: number;
}
/**
 * How many requests the service allows in what time. The app holds the rest back.
 */
export interface RequestLimit {
  /**
   * At most this many requests.
   */
  requests: number;
  /**
   * In so many seconds.
   */
  seconds: number;
}
/**
 * state/connections.json: everything Sidegrid is connected to.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Connections".
 */
export interface Connections {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * Every connection.
   *
   * @maxItems 300
   */
  connections: SavedConnection[];
}
/**
 * A connection the user has made. Secrets are kept elsewhere, sealed.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SavedConnection".
 */
export interface SavedConnection {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * What it belongs to: a source of Sidegrid's own, or a package and its kind of connection.
   */
  for: string;
  /**
   * Where it is.
   */
  address?: string;
  /**
   * What was filled in, without secrets.
   */
  fields?: {};
  /**
   * The secret fields that are kept.
   */
  secrets?: Id[];
  /**
   * The server's own certificate that was accepted, by its fingerprint.
   */
  certificate?: string;
  /**
   * Not read for now.
   */
  off?: boolean;
}
/**
 * One place that shows a screen: a monitor, a tablet, a small panel or a web page in another program.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Display".
 */
export interface Display {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * window: Sidegrid's own full-screen window on a monitor. page: a web page anywhere.
   */
  kind: "window" | "page";
  /**
   * With window: which monitor, by the name Windows gives it. Needed with window.
   */
  monitor?: string;
  /**
   * With window: Windows' own path of that monitor. Two of the same make have the same name, and this tells them apart. Left out: the only monitor with that name.
   */
  path?: string;
  taken?: TakenFrom;
  screen?: PartName;
  page?: Id;
  /**
   * false: rules don't change its page. Left out: true.
   */
  rules?: boolean;
  /**
   * Minutes rules wait after a touch. 5 when left out.
   */
  rest?: number;
  /**
   * Shows which page it's on, and lets a finger swipe between them. Left out: false.
   */
  dots?: boolean;
  /**
   * false: no mouse pointer. Left out: true.
   */
  cursor?: boolean;
  /**
   * false: the pinned layer isn't shown. Left out: true.
   */
  pinned?: boolean;
  /**
   * false: no island. Left out: true.
   */
  island?: boolean;
  /**
   * How much the effects of a theme are drawn. With calm and none the background stands still too. Left out: all.
   */
  effects?: "all" | "calm" | "none";
  /**
   * At most this many pictures a second. Left out: 60.
   */
  fps?: number;
  /**
   * false: nothing is blurred behind alerts, the island and cards, whoever wants it: the theme, or a card by its look. Left out: true.
   */
  blur?: boolean;
  /**
   * false: gauges jump instead of glide. Left out: true.
   */
  glide?: boolean;
  /**
   * false: graphs don't glow. Left out: true.
   */
  glow?: boolean;
  /**
   * In per cent. Left out: 100.
   */
  brightness?: number;
  idle?: IdleDim;
  /**
   * Moves the picture a little now and then, for panels that burn in. Left out: false.
   */
  shift?: boolean;
  /**
   * With page: asks the browser to keep the device's screen on while the page is seen. At an address without https, where a browser has no way for it, a silent dark clip behind the page keeps it on, if the browser lets it. Left out: false.
   */
  awake?: boolean;
  /**
   * With page: the first tap after it was loaded has it fill the device's screen, where the browser can. Left out: false.
   */
  full?: boolean;
  /**
   * Loads again every night. Left out: true.
   */
  refresh?: boolean;
  /**
   * An agent may be answered from it. Left out: false.
   */
  answer?: boolean;
  /**
   * It may press Stream Deck keys. Left out: false.
   */
  press?: boolean;
  touch?: TouchTuning;
  gestures?: Gestures;
  panel?: TouchPanel;
  /**
   * What its address is recognised by. Never shown again. Left out: none, so it is known by its name.
   */
  key?: string;
}
/**
 * With page: Rust Panel took it over from Sidegrid's own window on this monitor. Sidegrid writes it, to offer the way back.
 */
export interface TakenFrom {
  /**
   * The name Windows gives it.
   */
  monitor: string;
  /**
   * Windows' own path of it.
   */
  path: string;
}
/**
 * Dims when nobody has touched it. Left out: it does not dim.
 */
export interface IdleDim {
  /**
   * Minutes without a touch until it dims.
   */
  minutes: number;
  /**
   * How bright it is then, in per cent. 0 is dark.
   */
  brightness: number;
}
/**
 * How fingers are read on one display.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "TouchTuning".
 */
export interface TouchTuning {
  /**
   * How far a tap may move, in px.
   */
  slop?: number;
  /**
   * How long a hold is, in ms.
   */
  hold?: number;
  /**
   * How far a swipe is, in px.
   */
  swipe?: number;
  /**
   * How fast a flick is, in px a second.
   */
  flick?: number;
  /**
   * How close in time several fingers count as one touch, in ms.
   */
  together?: number;
  /**
   * How far ahead a finger is guessed, in ms.
   */
  predict?: number;
  /**
   * For finding out what's wrong with a touch screen: dots where fingers are, a strip with what was read, and the actions touches led to.
   *
   * @maxItems 3
   */
  show?:
    | []
    | ["dots" | "strip" | "actions"]
    | ["dots" | "strip" | "actions", "dots" | "strip" | "actions"]
    | ["dots" | "strip" | "actions", "dots" | "strip" | "actions", "dots" | "strip" | "actions"];
}
/**
 * What several fingers do on a whole display, wherever on it they come down. What lies under them isn't pressed then. Two that swipe to the left or right turn the page, and nothing here changes that.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Gestures".
 */
export interface Gestures {
  two?: TwoFingers;
  three?: ThreeFingers;
}
/**
 * What two fingers do.
 */
export interface TwoFingers {
  up?: Actions;
  down?: Actions;
}
/**
 * What three fingers do.
 */
export interface ThreeFingers {
  tap?: Actions;
  left?: Actions;
  right?: Actions;
  up?: Actions;
  down?: Actions;
}
/**
 * A touchscreen that Sidegrid reads over USB itself, past Windows. Left out: it has none, or Windows handles it.
 */
export interface TouchPanel {
  /**
   * Where it is plugged in, as GET /api/touchscreens names it. No other touchscreen is ever read for this display.
   */
  port: string;
  /**
   * Which one it is, by its numbers, such as 222A:0001. Another one at that place isn't read: what is set here was measured on this one. Left out: whichever is there is read.
   */
  usb?: string;
  /**
   * Of the panel, in px. Left out: the display's page covers all of it.
   */
  width?: number;
  /**
   * Of the panel, in px. Left out: the display's page covers all of it.
   */
  height?: number;
  /**
   * Degrees to the right that its touches are turned by. Left out: 0.
   */
  turn?: 0 | 90 | 180 | 270;
  /**
   * Left and right are the other way round. Left out: false.
   */
  flipX?: boolean;
  /**
   * Top and bottom are the other way round. Left out: false.
   */
  flipY?: boolean;
  /**
   * Four places that were touched to set it right, not all on one line. Left out: it is right as it is.
   *
   * @minItems 4
   * @maxItems 4
   */
  points?: [TouchPoint, TouchPoint, TouchPoint, TouchPoint];
}
export interface TouchPoint {
  /**
   * Where the touchscreen said the finger was, turned and flipped: from the left and from the top, as shares of the whole from 0 to 1.
   *
   * @minItems 2
   * @maxItems 2
   */
  touch: [number, number];
  /**
   * Where the finger was, as shares of the display.
   *
   * @minItems 2
   * @maxItems 2
   */
  at: [number, number];
}
/**
 * state/displays.json: every display and what it shows.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Displays".
 */
export interface Displays {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * Every display.
   *
   * @maxItems 100
   */
  displays: Display[];
}
/**
 * What an element that holds others may have.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementBox".
 */
export interface ElementBox {
  /**
   * The space between them.
   */
  gap?: number;
  /**
   * Across the direction they lie in.
   */
  align?: "start" | "center" | "end";
  /**
   * Along the direction they lie in.
   */
  justify?: "start" | "center" | "end" | "between";
  /**
   * A surface of its own. plain shows it only while it has a state, such as today in a month. A value that holds another word than these is no surface.
   */
  box?: ("tile" | "plain") | ValueName;
  tile?: TileLook;
  tint?: ValueName;
  backdrop?: Backdrop;
}
/**
 * The command an element sends when it's moved. The app adds the new value.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementCommand".
 */
export interface ElementCommand {
  do?: ValueName;
  /**
   * What else the command needs to know.
   */
  with?: {
    [k: string]: string | number | boolean;
  };
}
/**
 * What every element may have.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementCommon".
 */
export interface ElementCommon {
  id?: Id;
  /**
   * What this part is called. Then it can be hidden on a card. Needs an id.
   */
  optional?: string;
  /**
   * Its share of the room that is left.
   */
  grow?: number;
  if?: Condition;
  /**
   * May go when there's no room. The highest number goes first, and only what makes room goes.
   */
  drop?: number;
}
/**
 * How the value of an element is written.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementFormat".
 */
export interface ElementFormat {
  format?: ValueFormat;
}
/**
 * How a list is chosen from, and what happens when it's too long.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementList".
 */
export interface ElementList {
  where?: Condition;
  /**
   * The field to sort by, such as item.name. A minus in front turns it round: -item.temp. Or a choice setting whose values are such fields: set.order. An empty one keeps the order they come in.
   */
  sort?: string;
  /**
   * At most this many. Left out, or from a setting: no more than 100 are drawn.
   */
  limit?: number | ValueName;
  /**
   * What happens to the ones there's no room for: say how many (more), show them in turn, scroll, or leave them out. With cut and across all, whole items go before parts of one. A card can choose another. more when left out.
   */
  overflow?: "more" | "turn" | "scroll" | "cut";
  /**
   * With turn: seconds until the next ones.
   */
  every?: number;
  empty?: Template;
}
/**
 * How a value is read, when it differs from what the value itself says.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementReading".
 */
export interface ElementReading {
  min?: Bound;
  max?: Bound;
  levels?: ElementLevels;
  unit?: Unit;
}
/**
 * How large an element is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementSize".
 */
export interface ElementSize {
  /**
   * A step, not pixels. The app makes everything as large as the card allows.
   */
  size?: "XS" | "S" | "M" | "L" | "XL" | "XXL";
}
/**
 * What an element means, for its colour.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementState".
 */
export interface ElementState {
  /**
   * What it means right now: a word, a value that holds one, or a condition per word.
   */
  state?:
    | StateWord
    | ValueName
    | {
        [k: string]: Condition;
      };
}
/**
 * Ready-made choices for the elements a theme doesn't draw itself.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementStyles".
 */
export interface ElementStyles {
  heading?: HeadingStyle;
  gauge?: GaugeStyle;
  bar?: BarStyle;
  trend?: TrendStyle;
  lamp?: LampStyle;
  spectrum?: SpectrumStyle;
}
/**
 * The title line of a card.
 */
export interface HeadingStyle {
  /**
   * 01, 02 … in front of each title.
   */
  number?: boolean;
  /**
   * A line after the title.
   */
  rule?: boolean;
  /**
   * false: no icon in front of the titles. Left out: true.
   */
  icon?: boolean;
}
/**
 * Every gauge.
 */
export interface GaugeStyle {
  /**
   * The form of a gauge that the theme has no drawing for: arc is open at the foot, ring is closed, hex has six sides.
   */
  style?: "arc" | "ring" | "hex";
  /**
   * Two to six of your drawings, dealt out gauge by gauge. One that all gauges have needs no word here: it is the file drawings/gauge.svg.
   *
   * @minItems 2
   * @maxItems 6
   */
  vary?:
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string];
}
/**
 * Every bar.
 */
export interface BarStyle {
  /**
   * solid is one piece, cells is many small blocks.
   */
  style?: "solid" | "cells";
  /**
   * How thick it is against the usual: 0.5 is half as thick.
   */
  thick?: number;
  /**
   * The fill lies still over the whole bar, and the value reveals it from its start: half full shows the first half of a gradient. Left out, the fill moves along with the value, so its end is always seen.
   */
  reveal?: boolean;
}
/**
 * Every graph over time, and the charts of lists.
 */
export interface TrendStyle {
  /**
   * How the values are drawn: a line, with or without what is under it (area, line), in steps, as columns (bars), as dots, as if drawn by hand, or as columns of short pieces (segments).
   */
  style?: "area" | "line" | "steps" | "bars" | "dots" | "hand" | "segments";
  /**
   * How thick the line is, in px.
   */
  width?: number;
  /**
   * How strong the colour under the line is, in per cent.
   */
  fill?: number;
  /**
   * Three thin lines behind it.
   */
  grid?: "none" | "lines" | "dashed";
  /**
   * A mark at the last value.
   */
  lead?: "none" | "dot" | "square";
  color?: LineColor;
  /**
   * With segments: from one piece to the next, in px.
   */
  pitch?: number;
}
/**
 * Every lamp.
 */
export interface LampStyle {
  /**
   * In which states it pulses.
   */
  pulse?: ("ok" | "on" | "warning" | "danger")[];
  /**
   * How many seconds one pulse takes. 1.8 when left out.
   */
  seconds?: number;
}
/**
 * Every spectrum of sound.
 */
export interface SpectrumStyle {
  style?: SoundStyle;
  /**
   * How wide a bar is, in px. 14 when left out.
   */
  width?: number;
  /**
   * Between two bars, in px. 3 when left out.
   */
  gap?: number;
  color?: LineColor;
  off?: Color;
  /**
   * A mark where a bar was highest, when the widget doesn't say.
   */
  peak?: boolean;
  ends?: SoundEnds;
  /**
   * line goes in a curve instead of straight from pitch to pitch.
   */
  smooth?: boolean;
  line?: SoundLine;
  coloring?: SoundColoring;
  glow?: SoundGlow;
}
/**
 * What a finger does. What can be touched needs "box": "tile".
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ElementTouch".
 */
export interface ElementTouch {
  tap?: Actions;
  hold?: Actions;
}
/**
 * An icon.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "IconSetting".
 */
export interface IconSetting {
  /**
   * Which kind of setting.
   */
  type: "icon";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * The icon until somebody changes it. "" is none.
   */
  default: IconName | "";
}
/**
 * The Dynamic Island of a screen: a small sign that opens when something happens. It lies over the page unless you reserve room.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Island".
 */
export interface Island {
  /**
   * Whether it is off. Left out: false.
   */
  off?: boolean;
  /**
   * What it shows when nothing happens: line (a line), hidden (nothing at all until something happens), or a list of what to show. Left out: [time].
   */
  idle?:
    | ("line" | "hidden")
    | ["time" | "date" | "values" | "next"]
    | ["time" | "date" | "values" | "next", "time" | "date" | "values" | "next"]
    | ["time" | "date" | "values" | "next", "time" | "date" | "values" | "next", "time" | "date" | "values" | "next"]
    | [
        "time" | "date" | "values" | "next",
        "time" | "date" | "values" | "next",
        "time" | "date" | "values" | "next",
        "time" | "date" | "values" | "next"
      ];
  /**
   * With values: which. Left out: none.
   *
   * @maxItems 3
   */
  values?: [] | [IslandValue] | [IslandValue, IslandValue] | [IslandValue, IslandValue, IslandValue];
  /**
   * With values: seconds until the next of them is shown. 0 or left out: all side by side.
   */
  every?: number;
  /**
   * Which edge it sits on. Left out: top.
   */
  edge?: "top" | "bottom" | "left" | "right";
  /**
   * notch sits on the edge, pill floats. Left out: pill.
   */
  shape?: "pill" | "notch";
  /**
   * The space to the edge, in px, for a pill. Left out: 8.
   */
  inset?: number;
  /**
   * How big it is. Left out: M.
   */
  size?: "S" | "M" | "L";
  /**
   * Finer than size. Left out: 1.
   */
  scale?: number;
  /**
   * Makes room for it, so nothing lies under it. Left out: false.
   */
  reserve?: boolean;
  /**
   * As the theme has it, black, or your own. Left out: theme.
   */
  colors?: ("theme" | "black") | IslandColors;
  /**
   * In per cent. Below 100 what's behind it is blurred. Left out: 100.
   */
  opacity?: number;
  /**
   * The line round it. Left out: none.
   */
  line?: "none" | "thin" | "glow";
  /**
   * Whether it casts a shadow. Left out: true.
   */
  shadow?: boolean;
  /**
   * A font of your own. Left out: the theme's.
   */
  font?: string;
  /**
   * How heavy the letters are. Left out: 600.
   */
  weight?: number;
  /**
   * Seconds in the clock. Left out: as everywhere else.
   */
  showSeconds?: boolean;
  /**
   * The hours of its clock. Left out: as everywhere else.
   */
  clock?: "12" | "24";
  /**
   * How it moves. Left out: lively.
   */
  motion?: "lively" | "smooth" | "none";
  /**
   * Notices of one kind become one, with a number. Left out: false.
   */
  group?: boolean;
  /**
   * Seconds an alert that waits for somebody keeps it open. Then it's a mark. 0 or left out: until a touch.
   */
  close?: number;
  /**
   * When it shows something by itself, the first that holds first: music, a game, a timer, an agent that waits. Left out: none.
   *
   * @maxItems 40
   */
  rules?: IslandRule[];
}
export interface IslandValue {
  value: ValueName;
  /**
   * Left out: the value's own name.
   */
  label?: string;
  icon?: AnyIcon;
  levels?: Levels;
}
export interface IslandColors {
  back: FreeColor;
  text: FreeColor;
}
export interface IslandRule {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  when: Condition;
  /**
   * Seconds it has to hold first. Left out: 0.
   */
  for?: number;
  /**
   * How long it shows, then it's gone, also when it still holds. Needed with "changes", which is true for a moment only.
   */
  seconds?: number;
  show: Template;
  icon?: AnyIcon;
  open?: Element;
  tap?: Actions;
  hold?: Actions;
  /**
   * Whether it is off. Left out: false.
   */
  off?: boolean;
}
/**
 * state/library.json: the tags of the pictures, videos and fonts in the library. The files themselves are in mine/files/.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Library".
 */
export interface Library {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * Every file that has tags.
   *
   * @maxItems 20000
   */
  files: LibraryFile[];
}
export interface LibraryFile {
  /**
   * Its name in the library, such as desk.webp. One that isn't there any more can come back.
   */
  id: string;
  /**
   * Words to find it by.
   *
   * @maxItems 30
   */
  tags: string[];
}
/**
 * On or off.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SwitchSetting".
 */
export interface SwitchSetting {
  /**
   * Which kind of setting.
   */
  type: "switch";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * Whether it is on until somebody changes it.
   */
  default: boolean;
}
/**
 * A number.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "NumberSetting".
 */
export interface NumberSetting {
  /**
   * Which kind of setting.
   */
  type: "number";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * What it is until somebody changes it.
   */
  default: number;
  /**
   * The lowest it can be.
   */
  min?: number;
  /**
   * The highest it can be.
   */
  max?: number;
  /**
   * How far one press goes.
   */
  step?: number;
  unit?: Unit;
  of?: Id;
  /**
   * Folded away under More settings. Left out: false.
   */
  more?: boolean;
}
/**
 * Text.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "TextSetting".
 */
export interface TextSetting {
  /**
   * Which kind of setting.
   */
  type: "text";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * What it says until somebody changes it.
   */
  default: string;
  /**
   * At most this many letters.
   */
  max?: number;
}
/**
 * A date and a time.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "TimeSetting".
 */
export interface TimeSetting {
  /**
   * Which kind of setting.
   */
  type: "time";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * Such as 2027-01-01T00:00, in this PC's time, or empty.
   */
  default: string;
}
/**
 * A value the user picks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ValueSetting".
 */
export interface ValueSetting {
  /**
   * Which kind of setting.
   */
  type: "value";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * A value's name, or empty.
   */
  default: string;
  /**
   * Only values of these types.
   *
   * @minItems 1
   */
  only?: [
    "number" | "text" | "word" | "bool" | "time" | "list" | "series" | "picture" | "video" | "color" | "meter",
    ...("number" | "text" | "word" | "bool" | "time" | "list" | "series" | "picture" | "video" | "color" | "meter")[]
  ];
}
/**
 * Several values the user picks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ValuesSetting".
 */
export interface ValuesSetting {
  /**
   * Which kind of setting.
   */
  type: "values";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * Which values are there until somebody changes them.
   *
   * @maxItems 60
   */
  default: ValueName[];
  /**
   * At most this many.
   */
  max?: number;
}
/**
 * A picture of the user's own.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "PictureSetting".
 */
export interface PictureSetting {
  /**
   * Which kind of setting.
   */
  type: "picture";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
}
/**
 * A list the user fills in, such as keys.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ListSetting".
 */
export interface ListSetting {
  /**
   * Which kind of setting.
   */
  type: "list";
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * A sentence more.
   */
  hint?: string;
  if?: Condition;
  /**
   * The heading it stands under in Edit, with all others that have the same.
   */
  group?: string;
  /**
   * What each item has.
   *
   * @minItems 1
   * @maxItems 12
   */
  fields:
    | [ListField]
    | [ListField, ListField]
    | [ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField, ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField, ListField, ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField, ListField, ListField, ListField, ListField, ListField]
    | [ListField, ListField, ListField, ListField, ListField, ListField, ListField, ListField, ListField, ListField]
    | [
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField
      ]
    | [
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField,
        ListField
      ];
  /**
   * At most this many.
   */
  max?: number;
  key?: Id;
  /**
   * The items until somebody changes them.
   *
   * @maxItems 100
   */
  default: {}[];
}
/**
 * A connection that stays open, so a change is seen at once. The app opens it, signs in and sends what is written here. plugin.js has a function with the same name, which can't send anything. It gets `messages`, all that came since the last call, and in its second argument `kept`: what it writes there it has again at the next call, 1 MB at most, and it is empty each time the connection was opened again.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "LiveConnection".
 */
export interface LiveConnection {
  /**
   * A WebSocket, or server-sent events. An event is given as { event, id, data }.
   */
  kind: "websocket" | "events";
  /**
   * Where it is: a path under the address of the connection. Fields are filled in, and never a secret.
   */
  path: string;
  connection?: Id;
  /**
   * The ask that is done each time before it is opened. In `last` is only the answer of this one.
   */
  after?: string;
  /**
   * Seconds until the last reading is too old to show, from when the connection was lost. 60 when left out. While it is open, no reading gets old.
   */
  keep?: number;
  signIn?: LiveSignIn;
  /**
   * What is sent when it is open and signed in, as JSON, with fields in braces and never a secret. Only for a WebSocket.
   *
   * @minItems 1
   * @maxItems 20
   */
  start?:
    | [{}]
    | [{}, {}]
    | [{}, {}, {}]
    | [{}, {}, {}, {}]
    | [{}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]
    | [{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}];
  /**
   * How a message is given to the function, and of an event its data. json when left out.
   */
  as?: "json" | "text";
  only?: LiveMatch;
  /**
   * The ask that is done again when a message came, at most once a second. The function can then be left out.
   */
  refresh?: string;
  /**
   * As in an ask. When there is a new name, the function is called with no messages.
   *
   * @minItems 1
   * @maxItems 8
   */
  watches?:
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string];
}
/**
 * For a server that is signed in to with a message. Only for a WebSocket. What `auth` of the connection says goes along anyway when it is opened.
 */
export interface LiveSignIn {
  when?: LiveMatch;
  /**
   * What is sent as JSON, with fields in braces: { "type": "auth", "token": "{token}" }. Only here may a secret be sent.
   */
  send: {};
  done: LiveMatch;
  refused?: LiveMatch;
}
/**
 * Which message is meant: one that has this in a field.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "LiveMatch".
 */
export interface LiveMatch {
  /**
   * Where the field stands in the JSON of the message, such as type.
   */
  at: string;
  /**
   * What the field is, or one of these.
   */
  is:
    | (string | number | boolean)
    | [string | number | boolean]
    | [string | number | boolean, string | number | boolean]
    | [string | number | boolean, string | number | boolean, string | number | boolean]
    | [string | number | boolean, string | number | boolean, string | number | boolean, string | number | boolean]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ];
}
/**
 * sidegrid.json: who made it and what it needs. What's inside is what lies in the folders, and its id is the folder's name.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Package".
 */
export interface Package {
  /**
   * The version of the format.
   */
  format: 1;
  /**
   * The name people see.
   */
  title: string;
  /**
   * One or two sentences.
   */
  about?: string;
  /**
   * Three numbers, such as 1.2.0. Higher is newer.
   */
  version: string;
  /**
   * Who made it.
   */
  author: string;
  /**
   * An SPDX name, such as MIT, or "All rights reserved".
   */
  license: string;
  /**
   * Fonts and pictures made by others, each with its licence.
   */
  credits?: string[];
  /**
   * Words to find it by.
   *
   * @maxItems 10
   */
  tags?:
    | []
    | [Id]
    | [Id, Id]
    | [Id, Id, Id]
    | [Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id, Id, Id];
  /**
   * What has to be there for it to work.
   */
  needs?: {
    /**
     * The oldest version of Sidegrid it works in.
     */
    sidegrid?: string;
    /**
     * Other packages it uses, each with the oldest version that works.
     */
    packages?: {
      [k: string]: string;
    };
  };
}
/**
 * One page of a screen.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Page".
 */
export interface Page {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  icon?: AnyIcon;
  theme?: ThemeChoice;
  background?: ScreenBackground;
  /**
   * false: no item in the rail. A swipe, and next and back, still come to it.
   */
  rail?: boolean;
  under?: Id;
  badge?: Condition;
  /**
   * false: the pinned layer isn't shown on this page.
   */
  pinned?: boolean;
  /**
   * The widgets on it.
   *
   * @maxItems 80
   */
  cards: Card[];
  /**
   * false: no island on this page.
   */
  island?: boolean;
}
export interface ThemeWithOptions {
  use: PartName;
  palette?: Id;
  /**
   * Its options and their values.
   */
  options?: {
    [k: string]: string | number;
  };
}
/**
 * What lies behind the cards, over the theme's own background.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ScreenBackground".
 */
export interface ScreenBackground {
  color?: FreeColor;
  gradient?: BackgroundGradient;
  picture?: Picture;
  /**
   * cover fills the display, contain shows all of it.
   */
  fit?: "cover" | "contain";
  /**
   * The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.
   *
   * @minItems 2
   * @maxItems 2
   */
  middle?: [number, number];
  /**
   * How it moves. Stands still when the user wants less movement.
   */
  motion?: "still" | "drift" | "zoom";
  /**
   * Of a video. 1 is as it was made.
   */
  speed?: number;
  /**
   * How much darker, in per cent.
   */
  dim?: number;
  /**
   * In px.
   */
  blur?: number;
  tint?: Tint;
}
/**
 * Two colours that go over into each other.
 */
export interface BackgroundGradient {
  from: FreeColor;
  to: FreeColor;
  /**
   * In degrees. 180 is downwards.
   */
  angle?: number;
}
/**
 * A colour over the picture.
 */
export interface Tint {
  color: FreeColor;
  /**
   * How strong, in per cent.
   */
  by: number;
}
/**
 * piece.json: a shared part, used in several widgets of your own. In the app it is called a shared part.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Piece".
 */
export interface Piece {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * The name people see.
   */
  title: string;
  icon?: IconName;
  /**
   * What may differ from place to place.
   *
   * @maxItems 12
   */
  takes?:
    | []
    | [Take]
    | [Take, Take]
    | [Take, Take, Take]
    | [Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take, Take, Take, Take, Take, Take]
    | [Take, Take, Take, Take, Take, Take, Take, Take, Take, Take, Take, Take];
  view: Element;
}
/**
 * Something that may differ in each place a shared part is used. Read it as take. and its id.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Take".
 */
export interface Take {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * value: the name of a value, such as cpu.load. text: words, with values in braces if you like.
   */
  type: "value" | "text";
  /**
   * What it is where a widget doesn't say. Without it every widget has to.
   */
  default?: string;
}
/**
 * Something that stays while the pages change: on an edge, or in place on the grid.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Pinned".
 */
export interface Pinned {
  id: Id;
  widget?: PartName;
  /**
   * Which of your connections it shows. Never in a package: the app asks.
   */
  connection?: string;
  /**
   * For a widget that can show several: which, or all.
   */
  connections?: "all" | [string, ...string[]];
  /**
   * The widget's settings, where they differ from its defaults.
   */
  settings?: {};
  layout?: Id;
  /**
   * Another title. Empty for none.
   */
  title?: string;
  icon?: AnyIcon;
  /**
   * Colours for this card, by role.
   */
  colors?: {
    [k: string]: FreeColor;
  };
  /**
   * theme as the theme draws it, plain without its lines and ornaments, none without a surface.
   */
  surface?: "theme" | "plain" | "none";
  /**
   * How solid the card is, in per cent, within what the theme allows.
   */
  opacity?: number;
  look?: CardLook;
  backdrop?: CardBackdrop1;
  /**
   * Larger or smaller than the app would make it. Larger only as far as it has room: nothing goes for it, and no text gets smaller or is cut. What is drawn beside the text, such as a gauge or a bar, can get smaller. A card that is full stays as it is.
   */
  scale?: number;
  /**
   * Changes to single values, by name.
   */
  values?: {
    [k: string]: ValueChange;
  };
  /**
   * Optional parts that aren't shown, by id.
   */
  hide?: Id[];
  /**
   * For lists with more than there's room for.
   */
  overflow?: "more" | "turn" | "scroll" | "cut";
  /**
   * The widget's own rules, by id: false switches one off.
   */
  opens?: {
    [k: string]: boolean;
  };
  tap?: Actions;
  hold?: Actions;
  /**
   * false: no effects on this card.
   */
  effects?: boolean;
  /**
   * Not shown, but kept.
   */
  off?: boolean;
  /**
   * Can't be moved in the studio by accident.
   */
  locked?: boolean;
  /**
   * Instead of a widget: the page rail. It runs along its edge, or in place along its longer side.
   *
   * @minItems 1
   * @maxItems 40
   */
  rail?: [RailItem, ...RailItem[]];
  style?: RailStyle;
  /**
   * What the studio calls it.
   */
  name?: string;
  /**
   * Which edge. Several on one edge lie beside each other, the first outermost.
   */
  edge?: "left" | "right" | "top" | "bottom";
  /**
   * room (when left out) takes its place off the page, float lies over it.
   */
  mode?: "room" | "float";
  /**
   * Across the edge, in px.
   */
  size?: number;
  /**
   * The space to the edge, in px.
   */
  inset?: number;
  /**
   * With float: hidden until it's swiped in from its edge.
   */
  drawer?: boolean;
  /**
   * Instead of an edge: a place on the grid, which it keeps on its pages.
   *
   * @minItems 4
   * @maxItems 4
   */
  at?: [number, number, number, number];
  /**
   * Only on these pages. Left out: on all.
   *
   * @minItems 1
   */
  pages?: [Id, ...Id[]];
}
/**
 * The picture behind the card. Without picture it is about the widget's own.
 */
export interface CardBackdrop1 {
  picture?: Picture;
  /**
   * How much of the picture the card covers, in per cent. 80 when left out.
   */
  dim?: number;
  /**
   * In px.
   */
  blur?: number;
  /**
   * The point of the picture that stays in view when it is cut off, in per cent from its left and from its top. [50, 50] when left out.
   *
   * @minItems 2
   * @maxItems 2
   */
  middle?: [number, number];
}
export interface RailPages {
  /**
   * All pages, in their own order. A new page gets its item by itself.
   */
  pages: true;
  /**
   * all (when left out) are the pages that are under no other. together are those that belong to the page that is shown: the page they are under, and all under it. Where none belongs to it there are no keys, and a rail with nothing else on it isn't there on that page and takes no room.
   */
  which?: "all" | "together";
  /**
   * Shows their names.
   */
  labels?: boolean;
  /**
   * Of the icon.
   */
  shape?: "as-is" | "rounded" | "circle";
  /**
   * What lies behind the icon.
   */
  plate?: "none" | "card" | "contrast";
}
export interface RailSpace {
  /**
   * Pushes what follows to the other end.
   */
  space: true;
}
export interface RailKey {
  id: Id;
  /**
   * The text on the key.
   */
  title: string;
  icon: AnyIcon;
  /**
   * Shows its name.
   */
  labels?: boolean;
  /**
   * Drawn in the theme's colour.
   */
  tint?: boolean;
  /**
   * Half as wide. Two that follow each other stand side by side, and one alone is in the middle. Where half a rail is less than 40 px of the display, they stand under each other.
   */
  half?: boolean;
  tap: Actions;
  hold?: Actions;
  badge?: Condition;
  /**
   * Of the icon.
   */
  shape?: "as-is" | "rounded" | "circle";
  /**
   * What lies behind the icon.
   */
  plate?: "none" | "card" | "contrast";
}
export interface RailWidget {
  id: Id;
  widget: PartName;
  /**
   * Which of your connections it shows. Never in a package: the app asks.
   */
  connection?: string;
  /**
   * For a widget that can show several: which, or all.
   */
  connections?: "all" | [string, ...string[]];
  /**
   * The widget's settings, where they differ from its defaults.
   */
  settings?: {};
  layout?: Id;
  /**
   * Optional parts that aren't shown, by id.
   */
  hide?: Id[];
  /**
   * Changes to single values, by name.
   */
  values?: {
    [k: string]: ValueChange;
  };
  tap?: Actions;
  hold?: Actions;
  /**
   * Colours for this card, by role.
   */
  colors?: {
    [k: string]: FreeColor;
  };
}
/**
 * How a rail and its keys are drawn. What is left out is as the theme has it, and the colours are always the theme's.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "RailStyle".
 */
export interface RailStyle {
  /**
   * How large the icons are. With S the keys are shorter too.
   */
  icons?: "S" | "M" | "L";
  /**
   * How large the names on the keys are, where they are shown.
   */
  names?: "S" | "M" | "L";
  /**
   * How the key of the page that is shown is marked: filled in the accent, outlined with it, with a line at its side, or only by the colour of its icon and name.
   */
  current?: "filled" | "outlined" | "line" | "color";
  /**
   * The space between the keys.
   */
  gap?: "close" | "usual" | "wide";
  /**
   * Where the keys stand when there is more room than they need. It does nothing on a rail with a space in it, which takes that room.
   */
  stand?: "start" | "middle" | "end" | "spread";
  /**
   * How round the corners of the rail are, in px, or pill for as round as they can be. It does nothing in a theme that draws the corners itself, such as cut ones.
   */
  corners?: number | "pill";
  /**
   * The same for its keys.
   */
  keyCorners?: number | "pill";
}
/**
 * plugin.json: what a plugin asks for and which values it brings. Readable without running it. What it may do is worked out from this file, so it can't be left out.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Plugin".
 */
export interface Plugin {
  /**
   * The version of the format.
   */
  format: 1;
  /**
   * What the user adds.
   *
   * @minItems 1
   * @maxItems 8
   */
  connections:
    | [Connection]
    | [Connection, Connection]
    | [Connection, Connection, Connection]
    | [Connection, Connection, Connection, Connection]
    | [Connection, Connection, Connection, Connection, Connection]
    | [Connection, Connection, Connection, Connection, Connection, Connection]
    | [Connection, Connection, Connection, Connection, Connection, Connection, Connection]
    | [Connection, Connection, Connection, Connection, Connection, Connection, Connection, Connection];
  /**
   * Other addresses its pictures and clips come from.
   *
   * @maxItems 20
   */
  hosts?:
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ];
  /**
   * Pictures and streams that need the sign-in: paths under the connection. The app fetches them. A * stands for one whole part of the path, such as Items/* /Images/Primary, and never for the first one, several, or anything after the ?.
   *
   * @maxItems 20
   */
  pictures?:
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ];
  /**
   * What to ask, by name.
   */
  asks: {
    [k: string]: Ask;
  };
  /**
   * Connections that stay open, by name. No name can also be one of asks.
   */
  live?: {
    [k: string]: LiveConnection;
  };
  /**
   * Every value, by name. A widget reads them as this. and the name.
   */
  values: {
    [k: string]: Value;
  };
  /**
   * Every command, by name.
   */
  commands?: {
    [k: string]: PluginCommand;
  };
}
/**
 * What is known about a value before it has been read: its type, unit, scale and name.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Value".
 */
export interface Value {
  /**
   * The name people see when they choose a value.
   */
  label?: string;
  /**
   * A shorter name for tight places, such as CPU for the processor's load: alerts show it, including on the island. If omitted, the label is used. Fields of a list don't need one: alerts show the name of the row.
   */
  short?: string;
  icon?: IconName;
  /**
   * Left out, it's a number. time is milliseconds since 1970.
   */
  type?:
    "number" | "text" | "word" | "bool" | "time" | "list" | "series" | "picture" | "video" | "color" | "meter" | "id";
  unit?: Unit;
  /**
   * A speed over a network, in B/s. It's written in bits a second when the user has chosen that. Left out: false.
   */
  network?: boolean;
  min?: Bound;
  max?: Bound;
  /**
   * What it goes in, in its own unit, such as 0.5 for a thermostat that goes in half degrees: a number, or the name of a value. What moves it, such as a fader, goes in these steps, counted from its lowest, and reaches its highest too. A value between two steps is shown as it is. Left out, or when that value isn't above 0: as finely as it is written.
   */
  step?: number | ValueName;
  levels?: Levels;
  format?: ValueFormat;
  /**
   * What each word means.
   */
  states?: {
    [k: string]: StateWord;
  };
  /**
   * What people read for each word.
   */
  map?: {
    [k: string]: string;
  };
  /**
   * Keeps its readings, for graphs and for @min, @mean and @max. On a field of a list it keeps them for each item, by the item's key, such as gpus.<key>.load.
   */
  history?: boolean;
  /**
   * How it's joined when a widget shows several connections.
   */
  together?: "sum" | "max" | "min" | "mean";
  /**
   * Asks before a widget from a package may show it. For notifications, appointments and agents.
   */
  private?: boolean;
  key?: Id;
  /**
   * For a list: what each item has.
   */
  fields?: {
    [k: string]: Value;
  };
}
/**
 * Something the plugin can do. The app sends it, so what it does can be read here.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "PluginCommand".
 */
export interface PluginCommand {
  /**
   * What it does, as on a key.
   */
  title: string;
  /**
   * A sentence more.
   */
  about?: string;
  /**
   * What it needs to know.
   */
  with?: {
    [k: string]: CommandParameter;
  };
  /**
   * Has to be held, or touched twice. A widget can't leave that out.
   */
  confirm?: "hold" | "twice";
  send: SendRequest;
  connection?: Id;
  /**
   * The ask that is done again right after, by its name, so the change is seen at once.
   */
  refresh?: string;
  done?: CommandDone;
}
/**
 * What is sent to the connection.
 */
export interface SendRequest {
  /**
   * How it is sent.
   */
  method: "POST" | "PUT" | "PATCH" | "DELETE";
  /**
   * Where it goes: a path under the address of the connection. Names in braces are filled in.
   */
  path: string;
  /**
   * Sent as JSON. Names in braces are filled in.
   */
  body?: {};
  form?: Form;
}
/**
 * For a server that answers with 200 also when it refuses. Without it, every such answer means that it was done.
 */
export interface CommandDone {
  /**
   * Where a field stands in the JSON that comes back, such as status.
   */
  at: string;
  /**
   * It was done when the field is this, or one of these.
   */
  is:
    | (string | number | boolean)
    | [string | number | boolean]
    | [string | number | boolean, string | number | boolean]
    | [string | number | boolean, string | number | boolean, string | number | boolean]
    | [string | number | boolean, string | number | boolean, string | number | boolean, string | number | boolean]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ]
    | [
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean,
        string | number | boolean
      ];
  /**
   * Where the reason stands when it wasn't, such as error. Left out: the text of the field itself.
   */
  why?: string;
}
/**
 * When a page is shown by itself. The first rule in the list that holds wins.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Rule".
 */
export interface Rule {
  id: Id;
  when: Condition;
  page: Id;
  /**
   * Seconds it has to hold first. 3 when left out.
   */
  for?: number;
  /**
   * Kept, but not used.
   */
  off?: boolean;
}
/**
 * Several actions with one name, done one after another by Sidegrid.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Scene".
 */
export interface Scene {
  id: Id;
  /**
   * Its name.
   */
  title: string;
  icon?: IconName;
  when?: Condition;
  /**
   * Seconds that "when" has to hold first, and to be over before it goes back. Left out: 3.
   */
  for?: number;
  /**
   * What it changed goes back once "when" is over, if it began by itself. Left out: false, it stays.
   */
  back?: boolean;
  /**
   * What it does, in this order.
   *
   * @maxItems 20
   */
  steps:
    | []
    | [SceneStep]
    | [SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep]
    | [SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep, SceneStep]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ]
    | [
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep,
        SceneStep
      ];
}
export interface SceneStep {
  do: Action;
  /**
   * Seconds to wait before it. Left out: none.
   */
  wait?: number;
  /**
   * What happens when it fails: the scene stops there, or goes on with the next step. Left out: stop.
   */
  else?: "stop" | "go-on";
}
/**
 * state/scenes.json: every scene.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Scenes".
 */
export interface Scenes {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * Every scene, in the order they are listed.
   *
   * @maxItems 100
   */
  scenes: Scene[];
}
/**
 * screen.json: a set of pages made for one shape of display.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Screen".
 */
export interface Screen {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * The name people see.
   */
  title: string;
  /**
   * What it's for, in a sentence.
   */
  about?: string;
  size: ScreenSize;
  grid: Grid;
  /**
   * On a display of another shape: fill stretches the cells, keep leaves empty edges. fill when left out.
   */
  fit?: "fill" | "keep";
  theme: ThemeChoice;
  background?: ScreenBackground;
  cards?: AllCards;
  /**
   * A font of your own for all text: a name from your library.
   */
  font?: string;
  /**
   * Offered as a start for new screens.
   */
  template?: boolean;
  /**
   * The pages, in order.
   *
   * @minItems 1
   * @maxItems 60
   */
  pages: [Page, ...Page[]];
  /**
   * Which page is shown by itself, and when. The first that holds wins.
   *
   * @maxItems 100
   */
  rules?: Rule[];
  /**
   * What stays while the pages change.
   *
   * @maxItems 40
   */
  pinned?: Pinned[];
  island?: Island;
  /**
   * Only in a package: alerts that go with the screen. Whoever uses it is asked, and then they are among their own. One for this screen alone names it in screens.
   *
   * @maxItems 300
   */
  alerts?: Alert[];
}
/**
 * The display it was made for.
 */
export interface ScreenSize {
  /**
   * In px.
   */
  width: number;
  /**
   * In px.
   */
  height: number;
}
/**
 * What the cards are laid out on: columns and rows of the same size.
 */
export interface Grid {
  /**
   * How many side by side.
   */
  columns: number;
  /**
   * How many under each other.
   */
  rows: number;
  /**
   * Between the cards, in px.
   */
  gap?: number;
  /**
   * Round all of them, in px. With 0 they go to the edges of the screen, and keep the gap to what is pinned beside them.
   */
  pad?: number;
}
/**
 * What holds for every card of the screen, unless the card says otherwise.
 */
export interface AllCards {
  /**
   * How solid all cards are, in per cent, within what the theme allows.
   */
  opacity?: number;
}
/**
 * state/sent.json: what was sent to Themely from this PC, and what everything in it is called there. The app writes it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Sent".
 */
export interface Sent {
  /**
   * The version of the format.
   */
  format: 1;
  /**
   * By the id of the package.
   */
  packages: {
    [k: string]: SentPackage;
  };
}
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SentPackage".
 */
export interface SentPackage {
  /**
   * What it is of here: widgets mine/load, themes mine/blue or packages acme.box.
   */
  of: string;
  title?: string;
  about?: string;
  license?: string;
  credits?: string[];
  names: SentNames;
  last?: SentLast;
  trying?: SentLast;
  /**
   * What it is of here was deleted, in this version. What has its name now is another thing.
   */
  gone?: string;
}
/**
 * By what each is called here: its name in the package. A name is never given to another one, also when what had it is gone.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SentNames".
 */
export interface SentNames {
  widgets?: {
    [k: string]: Id;
  };
  themes?: {
    [k: string]: Id;
  };
  screens?: {
    [k: string]: Id;
  };
}
/**
 * The last version that Themely took, and how it went as far as anybody knows here.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "SentLast".
 */
export interface SentLast {
  version: string;
  /**
   * What Themely calls it.
   */
  submission: string;
  /**
   * In milliseconds since 1970.
   */
  at: number;
  state: string;
  why?: string;
  productUrl?: string;
  editUrl?: string;
}
/**
 * state/settings.json: how the app itself behaves.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Settings".
 */
export interface Settings {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  start?: StartSettings;
  look?: LookSettings;
  units?: UnitSettings;
  network?: NetworkSettings;
  /**
   * The user's own names for values, by the id of the value: people read this one wherever the value is shown. Left out: each has the name its source gives it.
   */
  names?: {
    [k: string]: string;
  };
  sources?: SourceSettings;
  updates?: UpdateSettings;
  backups?: BackupSettings;
  safety?: SafetySettings;
  games?: GamesSettings;
  notices?: NoticeSettings;
  pc?: PcSettings;
  energy?: EnergySettings;
  calendar?: CalendarSettings;
  /**
   * Writes more down, for finding a fault. Left out: false.
   */
  debug?: boolean;
  touch?: TouchSettings;
  /**
   * What a display without a choice of its own shows: the one that fits best, or always this. Left out: fit.
   */
  screen?: "fit" | PartName;
}
/**
 * What happens when Windows and the app start.
 */
export interface StartSettings {
  /**
   * Starts with Windows, in the tray. Left out: false.
   */
  login?: boolean;
  /**
   * Opens the studio at start. Left out: true.
   */
  open?: boolean;
  /**
   * Closing the window leaves it running in the tray. Left out: true.
   */
  tray?: boolean;
  /**
   * Remembers the size and place of its windows. Left out: true.
   */
  bounds?: boolean;
}
/**
 * How Sidegrid's own windows look.
 */
export interface LookSettings {
  /**
   * How Sidegrid's own windows look: dark, light, or as Windows has it. A display looks like its theme. Left out: dark.
   */
  mode?: "dark" | "light" | "windows";
  /**
   * In per cent. Left out: 100.
   */
  zoom?: number;
}
/**
 * How values are written.
 */
export interface UnitSettings {
  /**
   * Celsius or Fahrenheit. Left out: C.
   */
  temperature?: "C" | "F";
  /**
   * The unit of wind. Left out: m/s.
   */
  wind?: "m/s" | "km/h" | "mph" | "kn";
  /**
   * How speeds over the network are written: in bytes or in bits a second. Left out: B/s.
   */
  network?: "B/s" | "bit/s";
  /**
   * Left out: windows, as Windows has it.
   */
  clock?: "24" | "12" | "windows";
  /**
   * Whether the time on the island shows seconds, where the island doesn't say. A clock on a card has a setting of its own. Left out: true.
   */
  showSeconds?: boolean;
  /**
   * The language dates are written in. Left out: the language of Windows.
   */
  date?: string;
  /**
   * The first day of the week. Left out: windows, as Windows has it.
   */
  week?: "monday" | "sunday" | "saturday" | "windows";
}
/**
 * Who may connect, and where readings come from.
 */
export interface NetworkSettings {
  /**
   * Other devices on the network may connect. Left out: false.
   */
  others?: boolean;
  /**
   * Where the server listens. Left out: 3922, or 3932 in the preview app.
   */
  port?: number;
  /**
   * Other names this PC is reached by. Left out: none.
   *
   * @maxItems 20
   */
  names?:
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ];
  /**
   * Where on your own network a Web page widget may show pages from, such as http://192.168.1.20:8123. A display knows a new one once its page is loaded again. Left out: only pages on the internet, over https.
   *
   * @maxItems 20
   */
  pages?:
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ];
  /**
   * Another PC may edit, after pairing. Left out: false.
   */
  edit?: boolean;
  /**
   * false: the server isn't started again after a crash. Left out: true.
   */
  restart?: boolean;
  data?: DataApi;
}
/**
 * Where the readings come from. Left out: the first source that is found.
 */
export interface DataApi {
  /**
   * Where the program with the readings answers.
   */
  address: string;
}
/**
 * What the user calls the sources, and which are hidden.
 */
export interface SourceSettings {
  /**
   * The user's own names for sources, by the id of the source: people read this one wherever the source is named. Left out: each has the name it came with.
   */
  names?: {
    [k: string]: string;
  };
  /**
   * The sources, by their ids, whose values aren't offered where one is chosen. What uses them goes on as it is. Left out: none.
   *
   * @maxItems 500
   */
  hidden?: string[];
}
/**
 * New versions of the app and of packages.
 */
export interface UpdateSettings {
  /**
   * stable has what is tried, beta what comes next. Left out: stable.
   */
  channel?: "stable" | "beta";
  /**
   * Looks for updates at start. Left out: true.
   */
  check?: boolean;
  /**
   * Downloads them in the background. Left out: false.
   */
  download?: boolean;
  /**
   * Packages from Themely update by themselves when they want nothing more. Left out: true.
   */
  packages?: boolean;
}
/**
 * Backups on a schedule. A backup that is put back leaves this as it is.
 */
export interface BackupSettings {
  /**
   * day: at 12:00. week: on Monday at 12:00. A time that passed while the PC was off or asleep is made up once. Left out: off.
   */
  every?: "off" | "day" | "week";
  /**
   * So many of those on a schedule stay. The oldest go when a new one is made. Left out: 7.
   */
  keep?: number;
}
/**
 * What a display and a package may do.
 */
export interface SafetySettings {
  /**
   * Keys may start programs you have approved. Left out: false.
   */
  commands?: boolean;
  /**
   * The programs a key may start. Left out: none.
   *
   * @maxItems 200
   */
  approved?: Program[];
  /**
   * Only writes down what would have been started. Left out: false.
   */
  try?: boolean;
  /**
   * Keys may start the games on this PC, as long as they may start programs. Left out: false.
   */
  games?: boolean;
  /**
   * Keys may run the actions of Streamer.bot. Left out: false.
   */
  streamerbot?: boolean;
  /**
   * Keys may make clips and markers, change the title and category, run ads and give shout-outs on the user's Twitch channel. Left out: false.
   */
  twitch?: boolean;
  /**
   * Scenes may change Windows' wallpaper, and arrange the monitors as the user remembered them. Left out: false.
   */
  desktop?: boolean;
  /**
   * Keys may start and stop the stream in OBS or Meld Studio. Left out: false.
   */
  stream?: boolean;
  /**
   * Agents may be answered from a display. Left out: false.
   */
  agents?: boolean;
  /**
   * The scripts of widgets and of themes' effects may run on displays. Left out: true.
   */
  scripts?: boolean;
  /**
   * The sites a Web page widget may keep you signed in to, each as https://example.com. Anyone at such a display can use them as you. An http address must also be in network.pages. Left out: none.
   *
   * @maxItems 40
   */
  sites?: string[];
}
export interface Program {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * The program.
   */
  run: string;
  /**
   * What it's started with.
   *
   * @maxItems 40
   */
  with?: string[];
}
/**
 * The games on this PC.
 */
export interface GamesSettings {
  /**
   * Games that no shop on this PC knows. Left out: none.
   *
   * @maxItems 200
   */
  own?: OwnGame[];
}
export interface OwnGame {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  program: Id;
  /**
   * Its cover, from the library.
   */
  picture?: string;
  /**
   * Its wide picture, from the library.
   */
  wide?: string;
}
/**
 * Windows' notifications, for alerts. Left out: they are not read.
 */
export interface NoticeSettings {
  /**
   * The programs whose notifications Sidegrid may read, by the names Windows has. Left out: none, and no notification is read.
   *
   * @maxItems 60
   */
  apps?: string[];
  /**
   * Of every program, also of those that are installed later. It never comes from a file or a backup of another PC. Left out: false.
   */
  every?: boolean;
}
/**
 * Which part of this PC the values of one processor, graphics card and network card are of.
 */
export interface PcSettings {
  /**
   * The processor, by the name Sidegrid shows. Left out: the first.
   */
  cpu?: string;
  /**
   * The graphics card, by the name Sidegrid shows. Left out: the one that does the work.
   */
  gpu?: string;
  /**
   * The network card, by the name Sidegrid shows. Left out: the one that moves the most.
   */
  adapter?: string;
}
/**
 * What the energy costs, and by which reading it is counted.
 */
export interface EnergySettings {
  /**
   * The price of one kWh, in the currency below. Left out: no cost is shown.
   */
  price?: number;
  /**
   * What stands before a cost, such as € or kr. Left out: nothing.
   */
  currency?: string;
  /**
   * The sensor that measures the whole PC, by its id in pc.sensors. Left out: processor and graphics card are counted.
   */
  sensor?: string;
}
/**
 * What counts as soon in the calendar.
 */
export interface CalendarSettings {
  /**
   * Minutes before an appointment from which it counts as near. Left out: 15.
   */
  near?: number;
}
/**
 * The touchscreens that Sidegrid reads itself.
 */
export interface TouchSettings {
  /**
   * Reads touchscreens over USB. false: every one is let go, and none is opened. What was set up for them stays. Left out: true.
   */
  read?: boolean;
}
/**
 * A sky that moves and follows the weather. The text on it stays readable, and it stands still with less movement. The user's own picture replaces it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Sky".
 */
export interface Sky {
  kind: ValueName;
  if?: Condition;
  /**
   * This instead of the weather, to try it out.
   */
  show?: ("clear" | "cloud" | "rain" | "snow" | "hail" | "storm" | "fog") | ValueName;
  /**
   * Sunrise and sunset, for the night where kind doesn't say it.
   *
   * @minItems 2
   * @maxItems 2
   */
  sun?: [ValueName, ValueName];
  stays?: ValueName;
  wind?: ValueName;
  from?: ValueName;
  /**
   * Where it blows to, instead of the weather's wind.
   */
  blows?: ("none" | "left" | "right") | ValueName;
  /**
   * In per cent. Above 100 is more rain, snow and stars, but no thicker clouds.
   */
  strength?: number | ValueName;
  /**
   * In per cent.
   */
  speed?: number | ValueName;
  lightning?: SwitchOrName;
  clouds?: SwitchOrName;
}
/**
 * source.json: the values and commands of something Sidegrid itself reads. The same shape a plugin uses.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Source".
 */
export interface Source {
  /**
   * The version of the format.
   */
  format: 1;
  /**
   * The name people see.
   */
  title: string;
  /**
   * What it brings.
   */
  about?: string;
  /**
   * Seconds until a reading of this source is too old to show, and its values are empty. Left out: a reading never gets old.
   */
  keep?: number;
  /**
   * Every value, by name.
   */
  values?: {
    [k: string]: Value;
  };
  /**
   * Every command, by name.
   */
  commands?: {
    [k: string]: Command1;
  };
  places?: Places;
  connection?: SourceConnection;
}
/**
 * For a source that can be read for several places, such as the weather. weather.temp is the first place's, weather.<place>.temp another's, and a widget with this source reads its card's place as this.temp.
 */
export interface Places {
  /**
   * What one is called, such as Place or Computer.
   */
  title: string;
  /**
   * What the user fills in for each.
   *
   * @minItems 1
   * @maxItems 12
   */
  fields:
    | [ConnectionField]
    | [ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ];
}
/**
 * For a source that has to be told where something is, or how to get in, such as OBS.
 */
export interface SourceConnection {
  /**
   * What it is, such as OBS.
   */
  title: string;
  /**
   * A sentence more.
   */
  about?: string;
  /**
   * yours: the user types where it is. link: a private link, which is a key itself. It is kept sealed, and only its host is shown.
   */
  address?: "yours" | "link";
  /**
   * It is signed in to on the service's own page, and only Sidegrid's own sources have this. code: a code is typed in there. browser: its page sends the browser back. account: the page only says who the user is, and the field account can be filled in instead. program: a program on this PC asks the user, and there is no page.
   */
  signIn?: "code" | "browser" | "account" | "program";
  /**
   * What an address looks like.
   */
  example?: string;
  /**
   * The address that is filled in already.
   */
  default?: string;
  /**
   * There is never more than one.
   */
  one?: boolean;
  /**
   * It has virtual decks, which are added one by one, and Sidegrid makes the key for them itself. Only Sidegrid's own source has this.
   */
  decks?: boolean;
  /**
   * What else the user fills in.
   *
   * @maxItems 20
   */
  fields?:
    | []
    | [ConnectionField]
    | [ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField, ConnectionField]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ]
    | [
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField,
        ConnectionField
      ];
  /**
   * How to get the key or turn it on, step by step.
   *
   * @maxItems 12
   */
  setup?:
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string];
  /**
   * A text that has to be filled in at the service, exactly as it is. It is shown after the steps, with a button that copies it.
   */
  copy?: string;
}
/**
 * How a part looks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Style".
 */
export interface Style {
  box?: Box;
  text?: TextStyle;
  /**
   * For card: variants dealt out card by card, each added to box.
   *
   * @minItems 2
   * @maxItems 8
   */
  vary?:
    | [Box, Box]
    | [Box, Box, Box]
    | [Box, Box, Box, Box]
    | [Box, Box, Box, Box, Box]
    | [Box, Box, Box, Box, Box, Box]
    | [Box, Box, Box, Box, Box, Box, Box]
    | [Box, Box, Box, Box, Box, Box, Box, Box];
}
/**
 * How text looks. The app decides how large it is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "TextStyle".
 */
export interface TextStyle {
  /**
   * A name from fonts, or mono. What you change in a theme can also name a font of your library, as mine/ and its name there.
   */
  font?: string;
  /**
   * 100 to 900.
   */
  weight?: number | string;
  /**
   * All in capitals, all in small letters, or as it is written.
   */
  case?: "upper" | "lower" | "normal";
  /**
   * Between the letters, in em.
   */
  spacing?: number | string;
  /**
   * Leaning.
   */
  slant?: boolean;
  /**
   * Its size against the other texts, 0.4 to 1.3. Under 0.8 only for decimals and units.
   */
  scale?: number | string;
  fill?: Fill;
  outline?: Outline;
  shadow?: Shadows;
  glow?: Glow;
  underline?: Underline;
}
/**
 * A line round each letter.
 */
export interface Outline {
  /**
   * How thick it is, in px.
   */
  width: number | string;
  color: Color;
}
export interface UnderlineStyle {
  color?: Color;
  /**
   * How thick it is, in px.
   */
  width?: number | string;
  /**
   * What kind of line. solid when left out.
   */
  style?: "solid" | "double" | "wavy" | "dotted";
}
/**
 * theme.json: how everything looks. Only four colours are needed: screen, card, text and accent. What's left out comes from Classic.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Theme".
 */
export interface Theme {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * The name people see.
   */
  title: string;
  /**
   * One sentence.
   */
  about?: string;
  colors: Colors;
  palette?: Id;
  /**
   * Other sets of colours.
   *
   * @maxItems 24
   */
  palettes?: Palette[];
  /**
   * body is used for everything you don't give another font.
   *
   * @maxItems 12
   */
  fonts?:
    | []
    | [Font]
    | [Font, Font]
    | [Font, Font, Font]
    | [Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font, Font, Font, Font, Font, Font]
    | [Font, Font, Font, Font, Font, Font, Font, Font, Font, Font, Font, Font];
  /**
   * Boxes used in several places, by name.
   */
  boxes?: {
    [k: string]: Box;
  };
  /**
   * By part, or part:state, or part:state:state. A state only says what differs.
   */
  styles?: {
    [k: string]: Style;
  };
  background?: Background;
  icons?: IconStyle;
  cards?: ThemeCards;
  elements?: ElementStyles;
  motion?: Motion;
  effects?: Effects;
  /**
   * Settings the theme offers. Use one as "{depth}" anywhere.
   *
   * @maxItems 16
   */
  options?:
    | []
    | [Option]
    | [Option, Option]
    | [Option, Option, Option]
    | [Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option]
    | [Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option, Option]
    | [
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option
      ]
    | [
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option,
        Option
      ];
}
export interface Palette {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  colors?: Colors;
  /**
   * Values for options, so a palette can change a drawing too.
   */
  values?: {
    [k: string]: string | number;
  };
}
export interface Font {
  name: Id;
  /**
   * A woff2 in fonts/.
   */
  file: string;
  /**
   * 400, or 100 900 for one with every weight.
   */
  weight?: string;
  /**
   * The leaning version.
   */
  slant?: boolean;
}
/**
 * What lies behind the cards.
 */
export interface Background {
  fill?: Fill;
  /**
   * One of your drawings over the whole page, or several with the first at the back.
   */
  drawing?: string | [string] | [string, string] | [string, string, string] | [string, string, string, string];
}
/**
 * How icons are drawn.
 */
export interface IconStyle {
  /**
   * The width of their lines, for icons of 24 by 24. 2 when left out.
   */
  width?: number;
}
/**
 * What the user may choose for the cards.
 */
export interface ThemeCards {
  /**
   * How solid a card is at the least, in per cent, however see-through the user wants it. Left out: 0.
   */
  least?: number;
}
/**
 * What moves when a page changes.
 */
export interface Motion {
  arrival?: Arrival;
  page?: PageMotion;
}
/**
 * How the cards of a page come, for the effects of your own that are told of it.
 */
export interface Arrival {
  /**
   * Between one card and the next, in ms.
   */
  stagger?: number;
}
/**
 * How another page comes in.
 */
export interface PageMotion {
  /**
   * fade and float come in softly, slide from the side, wipe from edge to edge, turn like a leaf, none at once. It takes a third of a second.
   */
  style?: "fade" | "slide" | "wipe" | "turn" | "float" | "none";
}
/**
 * What lies over the page, or happens to a card now and then.
 */
export interface Effects {
  scanlines?: ScanlinesEffect;
  vignette?: VignetteEffect;
  grain?: GrainEffect;
  glitch?: GlitchEffect;
  flicker?: FlickerEffect;
  /**
   * Your own, as scripts.
   *
   * @maxItems 8
   */
  own?:
    | []
    | [OwnEffect]
    | [OwnEffect, OwnEffect]
    | [OwnEffect, OwnEffect, OwnEffect]
    | [OwnEffect, OwnEffect, OwnEffect, OwnEffect]
    | [OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect]
    | [OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect]
    | [OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect]
    | [OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect, OwnEffect];
}
/**
 * Thin dark lines over the page.
 */
export interface ScanlinesEffect {
  /**
   * 0 to 1.
   */
  strength?: number | string;
  /**
   * From one line to the next, in px, 2 to 100. 3 when left out.
   */
  pitch?: number | string;
  /**
   * How thick a line is, in px, 0.5 to 50. 1 when left out.
   */
  size?: number | string;
}
/**
 * The page is darker at its edges.
 */
export interface VignetteEffect {
  /**
   * 0 to 1.
   */
  strength?: number | string;
  /**
   * How far it reaches in from the edge, in per cent of the way to the middle. 45 when left out.
   */
  size?: number | string;
}
/**
 * Fine noise over the page.
 */
export interface GrainEffect {
  /**
   * 0 to 1.
   */
  strength?: number | string;
  /**
   * How large a grain is, in px, 0.5 to 10. 1 when left out.
   */
  size?: number | string;
}
/**
 * One card breaks up for a moment.
 */
export interface GlitchEffect {
  /**
   * 0 to 1.
   */
  strength?: number | string;
  /**
   * Seconds between two of them. 20 when left out.
   */
  every?: number | string;
}
/**
 * One card goes darker for a moment.
 */
export interface FlickerEffect {
  /**
   * 0 to 1.
   */
  strength?: number | string;
  /**
   * Seconds between two of them. 20 when left out.
   */
  every?: number | string;
}
export interface OwnEffect {
  /**
   * Shown to the user, who can switch it off.
   */
  name: string;
  /**
   * A script in effects/.
   */
  file: string;
  /**
   * behind the cards, on the cards under their text, or over everything.
   */
  layer: "behind" | "cards" | "over";
  /**
   * false leaves it out when the user wants less motion.
   */
  calm?: boolean;
}
export interface Option {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * What it is until somebody chooses.
   */
  default: string | number;
  /**
   * What there is to choose from. Left out: a number is typed in.
   *
   * @minItems 2
   * @maxItems 12
   */
  choices?:
    | [Choice, Choice]
    | [Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice]
    | [Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice, Choice];
  /**
   * The user doesn't see it: only palettes set it, with values.
   */
  hidden?: boolean;
}
export interface Choice {
  /**
   * What stands where the option is used.
   */
  value: string | number;
  /**
   * The name people see.
   */
  title: string;
}
/**
 * What the user changed in a theme. Kept apart, so the theme can be updated. A change that uses something the theme no longer has waits, and is shown.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "ThemeChanges".
 */
export interface ThemeChanges {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  theme: PartName;
  /**
   * The theme's version when they were made.
   */
  version?: string;
  /**
   * By palette. The empty name is the theme's standard one.
   */
  colors?: {
    [k: string]: Colors;
  };
  /**
   * Added to the theme's boxes of the same name.
   */
  boxes?: {
    [k: string]: Box;
  };
  /**
   * Added to the theme's styles, by part and state.
   */
  styles?: {
    [k: string]: Style;
  };
  elements?: ElementStyles;
  /**
   * A font of the user's own for all text: a name from the library.
   */
  font?: string;
  effects?: EffectChanges;
  /**
   * Ornaments that aren't shown.
   *
   * @maxItems 100
   *
   * Items: An ornament: its part and its name, such as card/caption.
   */
  hide?: string[];
}
/**
 * What is changed about its effects.
 */
export interface EffectChanges {
  /**
   * Effects that are switched off, by name.
   */
  off?:
    | "all"
    | []
    | [string]
    | [string, string]
    | [string, string, string]
    | [string, string, string, string]
    | [string, string, string, string, string]
    | [string, string, string, string, string, string]
    | [string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [string, string, string, string, string, string, string, string, string, string, string, string, string, string]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ]
    | [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string
      ];
}
/**
 * widget.json: which values to show and how they belong together. No colours, no sizes in pixels.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "Widget".
 */
export interface Widget {
  /**
   * The version of the format.
   */
  format: 1;
  savedBy?: SavedBy;
  /**
   * The name people see.
   */
  title: string;
  /**
   * What it shows, in a sentence.
   */
  about?: string;
  icon: IconName;
  size?: WidgetSize;
  needs?: Condition;
  idle?: Template;
  hint?: Template;
  /**
   * A source of Sidegrid's own that can have several places, such as weather. Its values are then read as this. A copy of a package's widget has its package here: pkg.f3nn3x.proxmox.
   */
  source?: string;
  /**
   * The card can show several connections at once. Lists are joined.
   */
  several?: boolean;
  /**
   * A picture from the data, behind the whole widget. Of a list, the first whose if holds counts.
   */
  backdrop?: Backdrop | [Backdrop, ...Backdrop[]];
  sky?: Sky;
  /**
   * With false, what its values mean never colours the whole card. true when left out.
   */
  alarms?: boolean;
  /**
   * How its card is shaped, or a choice setting that says so. capsule: with round ends, in every theme. flush: it reaches the edge of the screen beside it, with square corners there. Another word: as the theme has it.
   */
  shape?: ("capsule" | "flush") | string;
  /**
   * What the user can choose.
   *
   * @maxItems 60
   */
  settings?: Setting[];
  /**
   * Ready-made choices of settings.
   *
   * @maxItems 24
   */
  presets?: Preset[];
  /**
   * The widget's own memory, with what it starts as. Read it as my. and its name.
   */
  my?: {
    [k: string]: string | number | boolean;
  };
  /**
   * What the widget works out by itself and remembers, by its name in my.
   */
  decides?: {
    [k: string]: Decision;
  };
  /**
   * Counts over lists, each a number by its name in my: with ok here, {my.ok} is how many. Don't declare them in my. A count is empty while its list isn't known.
   */
  counts?: {
    [k: string]: Count;
  };
  /**
   * Seconds without a touch before my goes back to the start.
   */
  rest?: number;
  view?: Element;
  /**
   * Other arrangements, by name. pick chooses them, or the card.
   */
  layouts?: {
    [k: string]: Element;
  };
  /**
   * Which arrangement to use. The first that fits counts, otherwise view.
   *
   * @maxItems 24
   */
  pick?: Pick[];
  details?: Details;
  /**
   * The view comes from this script instead.
   */
  script?: "view.js";
  /**
   * With a script: every value it reads.
   *
   * @minItems 1
   * @maxItems 60
   */
  reads?: [ValueName, ...ValueName[]];
  /**
   * With a script: the drawings it makes, for the element draw.
   *
   * @maxItems 12
   */
  draws?:
    | []
    | [Id]
    | [Id, Id]
    | [Id, Id, Id]
    | [Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id, Id, Id, Id]
    | [Id, Id, Id, Id, Id, Id, Id, Id, Id, Id, Id, Id];
}
/**
 * How large a card with this widget is, in px, edges included.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WidgetSize".
 */
export interface WidgetSize {
  min?: WidgetSizeRoom;
  usual?: WidgetSizeRoom;
}
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WidgetSizeRoom".
 */
export interface WidgetSizeRoom {
  /**
   * In px.
   */
  width: number;
  /**
   * In px.
   */
  height: number;
}
/**
 * A name for a set of settings.
 */
export interface Preset {
  id: Id;
  /**
   * The name people see.
   */
  title: string;
  /**
   * Settings and their values.
   */
  settings: {};
}
/**
 * One word out of several.
 */
export interface Decision {
  /**
   * The word of the first one that holds counts. With none it is what my starts with.
   *
   * @minItems 1
   * @maxItems 24
   */
  first: [DecisionWord, ...DecisionWord[]];
  /**
   * Another word counts only once it has been the one for so many seconds. 0 when left out.
   */
  lasts?: number | ValueName;
}
/**
 * A word, and when it is the one.
 */
export interface DecisionWord {
  if?: Condition;
  say: Id;
}
/**
 * How many items of a list something is true of.
 */
export interface Count {
  of: ValueName;
  where?: Condition;
  value?: ValueName;
  /**
   * Only the items whose value means this, or one of these: by its own levels or states, as it is coloured. A number with levels that has reached neither warning nor danger is ok. What nothing judges, such as a number without levels, means none of these.
   */
  means?:
    | StateWord
    | [StateWord]
    | [StateWord, StateWord]
    | [StateWord, StateWord, StateWord]
    | [StateWord, StateWord, StateWord, StateWord]
    | [StateWord, StateWord, StateWord, StateWord, StateWord]
    | [StateWord, StateWord, StateWord, StateWord, StateWord, StateWord]
    | [StateWord, StateWord, StateWord, StateWord, StateWord, StateWord, StateWord]
    | [StateWord, StateWord, StateWord, StateWord, StateWord, StateWord, StateWord, StateWord]
    | [StateWord, StateWord, StateWord, StateWord, StateWord, StateWord, StateWord, StateWord, StateWord];
  well?: Template;
}
export interface Pick {
  below?: CardSize;
  /**
   * Only on a rail: one that lies, along the top or the bottom (across), or one that stands (down).
   */
  rail?: "across" | "down";
  if?: Condition;
  use: Id;
}
/**
 * For cards smaller than this.
 */
export interface CardSize {
  /**
   * In px.
   */
  width?: number;
  /**
   * In px.
   */
  height?: number;
}
/**
 * More about one item of a list. The app decides whether it opens in the card or over the page.
 */
export interface Details {
  /**
   * What remembers which one is open, such as my.open.
   */
  open: string;
  from: ValueName;
  title: Template;
  view: Element;
  /**
   * Rules that open one by themselves.
   *
   * @maxItems 8
   */
  opens?:
    | []
    | [Opening]
    | [Opening, Opening]
    | [Opening, Opening, Opening]
    | [Opening, Opening, Opening, Opening]
    | [Opening, Opening, Opening, Opening, Opening]
    | [Opening, Opening, Opening, Opening, Opening, Opening]
    | [Opening, Opening, Opening, Opening, Opening, Opening, Opening]
    | [Opening, Opening, Opening, Opening, Opening, Opening, Opening, Opening];
}
export interface Opening {
  id: Id;
  /**
   * The name people see, to switch it off.
   */
  title: string;
  when: Condition;
  /**
   * How many seconds it stays open. 20 when left out.
   */
  seconds?: number;
}
/**
 * The answer to POST /api/connections.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAddedConnection".
 */
export interface WireAddedConnection {
  id: string;
}
/**
 * The answer to POST /api/decks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAddedDeck".
 */
export interface WireAddedDeck {
  /**
   * It stays the same when the deck gets another name. deck.<id>.keys are its keys.
   */
  id: string;
}
/**
 * The answer to a file that was added to the library.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAddedFile".
 */
export interface WireAddedFile {
  /**
   * What it is called there. The server makes the name.
   */
  name: string;
  /**
   * The very same was there already, under this name.
   */
  had: boolean;
}
/**
 * The answer to GET and PUT /api/agents: the coding agents on this PC, and what Sidegrid writes in their settings. While it is off their settings are only read, and seen and files are only there, for GET /api/agents?lines=1 and right after it was switched off.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAgents".
 */
export interface WireAgents {
  on: boolean;
  codex: WireAgentsLimits;
  /**
   * Stands for all files and lines in this answer. Switching on takes it back, so nothing is written that nobody was shown.
   */
  seen?: string;
  files?: WireAgentFile[];
  /**
   * The folder with the copies of the settings from before each change. They stay when it is switched off. Left out: there are none.
   */
  copies?: string;
  /**
   * What was answered on a display, the newest first.
   */
  answers: WireAgentAnswer[];
}
/**
 * Whether Codex is asked for its limits.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAgentsLimits".
 */
export interface WireAgentsLimits {
  on: boolean;
  /**
   * The program that is started for it. Left out: it isn't found.
   */
  file?: string;
  /**
   * Why there are no limits now.
   */
  say?: string;
}
export interface WireAgentFile {
  agent: "claude" | "codex";
  title: string;
  /**
   * Where it is on this PC. Left out: Sidegrid has no folder to look in.
   */
  file?: string;
  /**
   * missing: the agent isn't on this PC. closed: it stays as it is, and say says why. without: nothing of Sidegrid is in it. with: all lines are in it. other: there are lines in it that aren't those in lines.
   */
  state: "missing" | "closed" | "without" | "with" | "other";
  say?: string;
  /**
   * What is written in it, or would be. Nothing else in the file is changed.
   */
  lines: WireAgentLine[];
  old?: WireAgentOld;
  copy?: WireAgentCopy;
}
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAgentsLine".
 */
export interface WireAgentLine {
  /**
   * Under which name it goes, such as hooks.Stop.
   */
  name: string;
  /**
   * As it stands in the file.
   */
  text: string;
}
/**
 * What InfoPanel Studio wrote in it, and what taking over from it does. Left out: there is nothing of it that is as InfoPanel Studio wrote it.
 */
export interface WireAgentOld {
  /**
   * What would be taken out.
   */
  goes: WireAgentLine[];
  /**
   * What is written in it then.
   */
  comes: WireAgentLine[];
  /**
   * The program that these lines start isn't on this PC any more.
   */
  gone: boolean;
  /**
   * The user's own line below the prompt, which InfoPanel Studio runs inside its own. It goes on in ours.
   */
  own?: string;
}
/**
 * The copy of the file as it was before the lines of InfoPanel Studio were taken out.
 */
export interface WireAgentCopy {
  /**
   * Where it is on this PC.
   */
  file: string;
  /**
   * The program that its lines start isn't on this PC any more.
   */
  gone: boolean;
}
/**
 * What was asked is never written down, only which tool it was for.
 */
export interface WireAgentAnswer {
  /**
   * When it was asked, in milliseconds since 1970.
   */
  at: number;
  agent: "claude" | "codex";
  project?: string;
  tool: string;
  /**
   * Whose display it was answered on. Left out: on none.
   */
  display?: string;
  /**
   * none: nobody answered in time, so the agent asked at the PC. gone: the agent didn't wait for it, because it was answered there or stopped.
   */
  answer: "allow" | "deny" | "none" | "gone";
}
/**
 * What POST /api/alerts/past answers: whether the alert is true now, and when it would have come in the last five minutes. Quiet hours and a mute don't count, nor that it is off.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAlertPast".
 */
export interface WireAlertPast {
  /**
   * What it waits for is true now, also while the alert is off. Never of a notification, or of what is only true for a moment.
   */
  holds: boolean;
  /**
   * Why it is never true. page: it asks for what only a display knows. countdown: it asks for a countdown, and each screen has its own. unread: it can't be read. Left out: it can be true.
   */
  never?: "page" | "countdown" | "unread";
  /**
   * The values it asks for that nobody knows now. Left out: it is never true, or asks for none.
   */
  lacks?: string[];
  /**
   * Since when all it asks for is known, five minutes ago at most, in milliseconds since 1970.
   */
  from: number;
  /**
   * Now, in milliseconds since 1970.
   */
  to: number;
  /**
   * Each time it would have come, the oldest first, in milliseconds since 1970. Left out: nobody can tell, because it is a notification, is never true, or asks for a value without a history.
   */
  times?: number[];
  /**
   * The values it asks for that have no history. Left out: all have one.
   */
  without?: string[];
}
/**
 * POST /api/alerts/past: an alert that needn't be saved.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAlertToLookBack".
 */
export interface WireAlertToLookBack {
  alert: Alert;
}
/**
 * GET /api/alerts: what is wrong now, the last 200 there were and the last 10 that were only tried out, the newest first, and how each alert stands.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAlertsNow".
 */
export interface WireAlertsNow {
  open: WireOpenAlert[];
  history: WireAlertsNowRow[];
  /**
   * In the order of the file. Empty when the file can't be read.
   */
  alerts: WireAlertStands[];
  /**
   * All are muted until then, in milliseconds since 1970. Left out: they aren't.
   */
  muted?: number;
}
export interface WireOpenAlert {
  /**
   * For POST /api/seen.
   */
  id: string;
  alert: string;
  title: string;
  severity: Severity;
  text: WireText;
  since: number;
  test: boolean;
}
/**
 * A text with the values it names, as they were at one moment. The page writes the numbers, as the user set them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireText".
 */
export interface WireText {
  /**
   * The text, with each value in braces as {name} or {name:format}.
   */
  template: string;
  values: WireNamed[];
}
export interface WireNamed {
  name: string;
  /**
   * Null: it was not known.
   */
  value: {
    [k: string]: unknown;
  };
  /**
   * The base unit of a number.
   */
  unit?: string;
}
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAlertsNowRow".
 */
export interface WireAlertsNowRow {
  alert: string;
  title: string;
  severity: Severity;
  text: WireText;
  /**
   * What was wrong, without a number, when it is about several values.
   */
  names?: string;
  /**
   * In milliseconds since 1970, as the other times.
   */
  started: number;
  ended?: number;
  seen?: number;
  /**
   * How it ended, when nobody had seen it.
   */
  why?: "over" | "expired" | "unknown" | "replaced" | "quiet" | "off" | "removed" | "stopped";
  /**
   * It came in quiet hours or while muted: only here.
   */
  quiet: boolean;
  test: boolean;
}
export interface WireAlertStands {
  id: string;
  /**
   * What it waits for is true now, also while the alert is off. Never of a notification, or of what is only true for a moment.
   */
  holds: boolean;
  /**
   * Why it is never true. page: it asks for what only a display knows. countdown: it asks for a countdown, and each screen has its own. unread: it can't be read. Left out: it can be true.
   */
  never?: "page" | "countdown" | "unread";
  /**
   * The values it asks for that nobody knows now. Left out: it is never true, or asks for none.
   */
  lacks?: string[];
  /**
   * Since when it holds, or did when it came, in milliseconds since 1970. Left out: it doesn't and isn't on.
   */
  since?: number;
  /**
   * It holds and comes then, in milliseconds since 1970: it hasn't held for long enough, or came not long ago.
   */
  waits?: number;
  /**
   * It came and isn't over. When it isn't in open, it came quietly or somebody has seen it.
   */
  on: boolean;
  /**
   * It is on, and somebody has seen it.
   */
  seen: boolean;
  /**
   * Why no display would show it if it came now. Left out: one would.
   */
  quiet?: "hours" | "muted";
  /**
   * When it came last, in milliseconds since 1970, without tests. Left out: it isn't in the history.
   */
  last?: number;
}
/**
 * The body of POST /api/answer: what somebody says to a request of an agent. Only a display can, and only one that may.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireAnswerAgent".
 */
export interface WireAnswerAgent {
  id: string;
  answer: "allow" | "deny";
  /**
   * The key was held. Without it nothing is allowed.
   */
  confirmed?: boolean;
}
/**
 * A backup that was made.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireBackup".
 */
export interface WireBackup {
  /**
   * What to call it when it is put back.
   */
  name: string;
  /**
   * What is not in it: files Sidegrid doesn't know or can't pack, and values that are kept for this PC alone.
   */
  left: string[];
}
/**
 * How much there is of what a backup has.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireBackupCounts".
 */
export interface WireBackupCounts {
  screens: number;
  /**
   * Of the user's own.
   */
  widgets: number;
  /**
   * The shared parts in them.
   */
  pieces?: number;
  /**
   * The same.
   */
  themes: number;
  /**
   * How many themes the user changed something about.
   */
  changes: number;
  /**
   * Pictures, videos, icons and fonts in the library.
   */
  files: number;
  displays: number;
  /**
   * Without their keys.
   */
  connections: number;
  alerts: number;
  scenes: number;
  settings: boolean;
  /**
   * By its settings other devices can connect.
   */
  others?: boolean;
}
/**
 * GET /api/backups: the backups there are, the newest first.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireBackups".
 */
export interface WireBackups {
  backups: WireBackupFile[];
  now?: WireBackupCounts;
}
export interface WireBackupFile {
  /**
   * What it is called.
   */
  name: string;
  /**
   * How large the file is.
   */
  bytes: number;
  /**
   * When it was made, such as 2026-01-31T18:30:00Z.
   */
  made: string;
  /**
   * you: the user made it. update: before another version changed anything. restore: before another one was put back. reset: before everything began anew. schedule: its time came. file: it was brought here. unknown: it doesn't say. Only some go by themselves: of those before an update or a restore the last ten stay, and of those on a schedule as many as the settings say.
   */
  why: "you" | "update" | "restore" | "reset" | "schedule" | "file" | "unknown";
  /**
   * The version of Sidegrid that made it. Left out: it doesn't say.
   */
  program?: string;
  inside?: WireBackupCounts;
  /**
   * What was installed when it was made. A backup has only their names.
   */
  packages: WireBackupPackage[];
  /**
   * What wasn't put in it, the first twenty. The keys never are, and nothing is said of them here.
   */
  left: string[];
  /**
   * How many more there are of those.
   */
  more?: number;
  /**
   * Why it can't be used, in a sentence. Left out: nothing is known against it.
   */
  problem?: string;
}
export interface WireBackupPackage {
  /**
   * Of the package.
   */
  id: string;
  title: string;
  /**
   * It is on this PC now.
   */
  here: boolean;
}
/**
 * GET /api/before-quit: what the user should know before Sidegrid closes.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireBeforeQuit".
 */
export interface WireBeforeQuit {
  /**
   * What changes outside Sidegrid when it closes, and what to do first. Left out: nothing.
   */
  say?: string;
}
/**
 * POST /api/check/<kind>/<id>: what the checker says about a document that isn't saved. With an error among them a save would be refused.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireChecked".
 */
export interface WireChecked {
  findings: WireFinding[];
}
/**
 * One thing wrong in a document, where it is and how to fix it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireFinding".
 */
export interface WireFinding {
  level: "error" | "warning" | "note";
  /**
   * Where in the file, such as pages[0].cards[2].at. Empty for the file as a whole.
   */
  at: string;
  /**
   * What is wrong.
   */
  problem: string;
  /**
   * What to do about it. May be empty.
   */
  fix: string;
}
/**
 * GET /api/connection-kinds: what can be added.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireConnectionKinds".
 */
export interface WireConnectionKinds {
  kinds: WireConnectionKind[];
}
export interface WireConnectionKind {
  /**
   * What a connection of this kind belongs to.
   */
  for: string;
  title: string;
  about?: string;
  /**
   * yours: the user types where it is. link: a private link, which is a secret itself. Left out: it has none.
   */
  address?: "yours" | "link";
  /**
   * The address it has already, such as https://finnhub.io. What is filled in goes there, and nowhere else.
   */
  to?: string;
  /**
   * A page that explains more.
   */
  help?: string;
  /**
   * It is signed in to with POST /api/connections/{id}/sign-in. code: a code is typed in on the service's page. browser: its page sends the browser back. account: the page only says who the user is, and the field account can be filled in instead. program: a program on this PC asks the user.
   */
  signIn?: "code" | "browser" | "account" | "program";
  /**
   * What an address looks like.
   */
  example?: string;
  /**
   * The address that is filled in already.
   */
  default?: string;
  /**
   * It is a place, searched by name with GET /api/places. What was found goes in fields: place, latitude, longitude and timezone.
   */
  place?: boolean;
  /**
   * There is never more than one.
   */
  one?: boolean;
  /**
   * It has virtual decks, in fields.decks, which are changed with /api/decks. Nobody types its key: Sidegrid makes it. Saving it again has the app asked again.
   */
  decks?: boolean;
  fields: ConnectionField[];
  /**
   * Fields that are asked for only while another one is something. Of several for one field all have to be so.
   */
  onlyWith?: WireOnlyWith[];
  /**
   * How to get the key or turn it on, step by step.
   */
  setup?: string[];
  /**
   * A text that has to be filled in at the service, exactly as it is.
   */
  copy?: string;
}
export interface WireOnlyWith {
  field: string;
  /**
   * The field it depends on, a choice.
   */
  with: string;
  /**
   * What that one can be.
   */
  is: string[];
}
/**
 * The body of PUT /api/connections/{id}/off.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireConnectionOff".
 */
export interface WireConnectionOff {
  /**
   * true: it is not read for now.
   */
  off: boolean;
}
/**
 * GET /api/connections: what Sidegrid is connected to, and how each one is doing. Never a secret.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireConnections".
 */
export interface WireConnections {
  connections: WireConnection[];
  /**
   * What is wrong with all of them, in a sentence: their file can't be read. Left out: nothing.
   */
  note?: string;
}
export interface WireConnection {
  id: string;
  title: string;
  /**
   * What it belongs to: for of its kind.
   */
  for: string;
  /**
   * Another one when it was changed. For changing it: from which one that is.
   */
  version: string;
  /**
   * Where it is. Of a private link, only the host.
   */
  address?: string;
  /**
   * What was filled in, without secrets.
   */
  fields: {
    [k: string]: unknown;
  };
  /**
   * The secrets it has, by the ids of their fields, and what a sign-in gave.
   */
  secrets: string[];
  /**
   * ok: it is read. waiting: nothing is known yet. off: the user turned it off. key: something has to be entered again. out: nobody is signed in, or not any more. wrong: it doesn't work now.
   */
  state: "ok" | "waiting" | "off" | "key" | "out" | "wrong";
  /**
   * The fingerprint of the server's own certificate that the user accepted. No other one is taken.
   */
  certificate?: string;
  /**
   * The fingerprint of the certificate the server shows now, when it isn't asked because of that. The user can accept it.
   */
  shows?: string;
  /**
   * With wrong: it is a program on this PC that isn't running now. Nothing has to be done about it.
   */
  away?: true;
  /**
   * Somebody is signing in on the service's page now.
   */
  signIn?: true;
  /**
   * Why, in a sentence.
   */
  say?: string;
}
/**
 * The body of POST /api/control: what a remote changes, in the order of these fields. All of it is done, or nothing. Whatever is left out stays as it is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireControl".
 */
export interface WireControl {
  display?: Id;
  screen?: PartName;
  /**
   * true: shows the display's own screen again.
   */
  own?: boolean;
  page?: Id;
  turn?: WireControlTurn;
  /**
   * Locks the page that is shown, so no rule and no finger turns it, or unlocks it. It holds until it is unlocked, also over a restart.
   */
  lock?: boolean;
  /**
   * How bright, in per cent.
   */
  brightness?: number;
  /**
   * What brightness was called first. The Stream Deck plugin that is out sends it.
   */
  dim?: number;
  /**
   * Shows or hides the island.
   */
  island?: boolean;
  /**
   * Mutes all alerts for so many minutes, or until it is told false.
   */
  mute?: boolean | number;
  /**
   * true: somebody has seen the alerts that the display shows, or, without a display, all that are open. There can be none.
   */
  seen?: boolean;
  test?: Id;
  /**
   * true: has the page of the display load anew. One that isn't connected now does nothing.
   */
  reload?: boolean;
}
/**
 * What GET /api/control/live sends to a remote, as server-sent events. Each property is the data of the event of that name. When there is nothing to say, a line that begins with a colon says that the connection is still there.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireControlLive".
 */
export interface WireControlLive {
  /**
   * The first event.
   */
  open?: {
    /**
     * Its name, for POST /api/control/live/{connection}/values.
     */
    connection: string;
    /**
     * The version of this format.
     */
    version: 1;
    /**
     * Milliseconds: the server speaks at least this often. One that hears nothing for three times this takes the connection for dead.
     */
    every: number;
  };
  state?: WireControlState;
  values?: WireControlNow;
  /**
   * The server is at another port now, and this connection ends.
   */
  moved?: {
    from: number;
    to: number;
  };
  /**
   * The remote was sent away: its key is no good any more, and the connection ends.
   */
  pair?: {};
}
/**
 * What a remote is told, by GET /api/control and by the state event of GET /api/control/live. No values, no text of an alert and nothing that an agent asks.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireControlState".
 */
export interface WireControlState {
  displays: WireControlDisplay[];
  /**
   * How many alerts are open that nobody has seen. None of those that are muted or quiet.
   */
  alerts: number;
  /**
   * How many requests of coding agents wait for an answer.
   */
  agents: number;
  /**
   * Every screen that can be shown.
   */
  screens: WireControlScreen[];
  /**
   * Every alert that can be tried out, with its title as it was written. Not how it stands.
   */
  tests: WireControlTest[];
  /**
   * Until when the alerts are muted, in milliseconds since 1970. Left out: they are not.
   */
  muted?: number;
}
export interface WireControlDisplay {
  id: string;
  title: string;
  /**
   * A page of it is open now.
   */
  connected: boolean;
  /**
   * The screen it shows now. Left out: none.
   */
  screen?: string;
  /**
   * The page it shows now. Empty when there is no screen.
   */
  page: string;
  /**
   * The pages of that screen, in their order.
   */
  pages: WireControlPage[];
  /**
   * Its page is locked.
   */
  locked: boolean;
  /**
   * Until when its rules wait, in milliseconds since 1970. Left out: they don't.
   */
  waits?: number;
  /**
   * In per cent.
   */
  brightness: number;
  /**
   * Its island can be seen: the page has one, it isn't off for this display, and nobody hid it.
   */
  island: boolean;
}
export interface WireControlPage {
  id: string;
  title: string;
  /**
   * One of Sidegrid's icons by its name, or a few letters. Left out: it has none, or a picture of the user's own.
   */
  icon?: IconName | WireControlLetters;
}
export interface WireControlLetters {
  letters: string;
}
export interface WireControlScreen {
  name: string;
  title: string;
}
export interface WireControlTest {
  id: string;
  title: string;
}
/**
 * What values are now, by GET /api/control/values/now and by the values event of GET /api/control/live.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireControlNow".
 */
export interface WireControlNow {
  /**
   * By their names. null: there is none by this name that a remote may read, or nothing is known of it now.
   */
  values: {
    [k: string]: unknown;
  };
}
/**
 * The body of POST /api/control/live/{connection}/values: the values that a remote wants from here on, in the place of those it asked for before.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireControlNames".
 */
export interface WireControlNames {
  /**
   * At most 200, each written out. Empty: none any more.
   */
  names: string[];
}
/**
 * What GET /api/control/values answers a remote that may read values: every one it can ask for. Private ones are left out.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireControlValues".
 */
export interface WireControlValues {
  values: WireControlValue[];
}
export interface WireControlValue {
  /**
   * What it is asked for by, such as cpu.temp.
   */
  name: string;
  /**
   * What people call it: the user's own name for it, when there is one.
   */
  title: string;
  /**
   * What people call the source it comes from: of a plugin, the name the user gave the connection. It tells two of the same title apart.
   */
  from: string;
  type: "number" | "text" | "word" | "bool" | "time" | "list" | "series" | "color" | "meter" | "id";
  /**
   * The unit of a number, such as °C. Left out: it has none.
   */
  unit?: string;
}
/**
 * The body of POST /api/decks and PUT /api/decks/{id}: a virtual deck in the Stream Deck app. What is left out stays as it is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireDeck".
 */
export interface WireDeck {
  /**
   * What it is called in the app too. No two decks have the same. A new one without a name is Sidegrid 1, Sidegrid 2 and so on.
   */
  name?: string;
  /**
   * How many keys are side by side. 5 for a new one.
   */
  columns?: number;
  /**
   * How many rows of keys. 3 for a new one.
   */
  rows?: number;
}
/**
 * GET /api/displays: every display, and how it is doing.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireDisplays".
 */
export interface WireDisplays {
  displays: WireDisplay[];
  /**
   * Until when the alerts are muted, in milliseconds since 1970. Left out: they are not.
   */
  muted?: number;
}
export interface WireDisplay {
  id: string;
  title: string;
  /**
   * It has a key.
   */
  paired: boolean;
  /**
   * The port where its key was good last. The server left that one, or another program had it, so it has to be let in again. Left out: that isn't why it has no key.
   */
  left?: number;
  /**
   * How many pages are connected with it now.
   */
  connections: number;
  /**
   * All of them came by https. Left out: not so, or none is connected.
   */
  secure?: boolean;
  /**
   * The screen it shows now. Left out: none.
   */
  screen?: string;
  page: string;
  /**
   * The pages of that screen.
   */
  pages: WirePage[];
  /**
   * Its page is locked.
   */
  locked: boolean;
  /**
   * Until when its rules wait, in milliseconds since 1970.
   */
  waits?: number;
  brightness: number;
  /**
   * Its island can be seen. Another PC that edits isn't told, and gets an empty page.
   */
  island: boolean;
}
export interface WirePage {
  id: string;
  title: string;
}
/**
 * The body of POST /api/do: a command, as an action has it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireDo".
 */
export interface WireDo {
  /**
   * The command, such as media.next.
   */
  do: string;
  /**
   * What it needs to know.
   */
  with?: {
    [k: string]: string | number | boolean;
  };
  /**
   * The card it comes from, by its id on the screen. games.start, scenes.run, scenes.stop, scenes.back and what begins with discord., streamerbot., twitch. or spotify. are refused to a display without it, and the card has to be one that sends that itself. A key of a rail is a card too.
   */
  card?: string;
  /**
   * It was held, or touched twice, as the command asks.
   */
  confirmed?: boolean;
  /**
   * For scenes.run: the version of the scenes, as their ETag has it, whose steps the user saw and confirmed. When they are another one by now, nothing is run and the answer is `changed`.
   */
  seen?: string;
  /**
   * For deck.press, when a key is to stay down as long as a finger is on it. down, then still at least every 2 seconds, then up. After 6 seconds without a word, or when the page's live connection ends, the key goes up. Left out: down and up at once.
   */
  finger?: "down" | "still" | "up";
  /**
   * The page's own live connection, as WireLiveOpen has it. A finger needs one.
   */
  connection?: string;
}
/**
 * Work that is not saved yet.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireDraft".
 */
export interface WireDraft {
  /**
   * The version it was made from. Left out for something new.
   */
  from?: string;
  /**
   * The document as it is now, finished or not.
   */
  doc: {};
  savedBy?: SavedBy;
}
/**
 * What the server answers when it refuses or cannot do something.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireError".
 */
export interface WireError {
  error: WireProblem;
}
export interface WireProblem {
  /**
   * What it is, in one word that stays the same: stale, broken, missing.
   */
  code: string;
  /**
   * A plain sentence for a person.
   */
  say: string;
  /**
   * With stale and broken: the version that is there now. Left out when nothing is there.
   */
  version?: string;
  /**
   * What the checker has against the document.
   */
  findings?: WireFinding[];
  /**
   * With leaves-out: what the backup doesn't have, the first twenty.
   */
  left?: string[];
  /**
   * How many more there are: of what the backup doesn't have, or of findings.
   */
  more?: number;
}
/**
 * The answer to POST /api/export: what the user has to know before it is saved.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireExport".
 */
export interface WireExport {
  /**
   * What to fetch it by: GET /api/export/<export>. It is given once, and only until another one is made.
   */
  export: string;
  /**
   * What the file is called.
   */
  file: string;
  /**
   * What the package is called.
   */
  id: string;
  title: string;
  bytes: number;
  /**
   * What is in it, a sentence each.
   */
  inside: WireMay[];
  /**
   * What was left out, and where or why.
   */
  left: WireMay[];
}
/**
 * One thing a package may do, as a person reads it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMay".
 */
export interface WireMay {
  /**
   * What it is.
   */
  say: string;
  /**
   * What is sent for it, to be written small under that.
   */
  more?: string;
}
/**
 * What the user has of one kind, without what is in them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireFiles".
 */
export interface WireFiles {
  files: WireFile[];
}
export interface WireFile {
  /**
   * Its name in the folder. Of the changes to a theme it is the package and the theme, like sidegrid/classic. In an address its / is written %2F.
   */
  id: string;
  /**
   * The name people see. Left out when the file cannot be read.
   */
  title?: string;
  /**
   * Changes with every byte of the file. Left out when it is busy.
   */
  version?: string;
  /**
   * Another program holds it for now.
   */
  busy?: boolean;
}
/**
 * GET /api/fonts/<name>: the files of a font in the library, for whoever draws with it. Each is at /api/fonts/<name>/<file>.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireFont".
 */
export interface WireFont {
  /**
   * The one that was named first.
   */
  faces: WireFontFace[];
}
/**
 * One file of a font.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireFontFace".
 */
export interface WireFontFace {
  /**
   * Its name in the library.
   */
  file: string;
  /**
   * 400, or 100 900 for one with every weight.
   */
  weight: string;
  /**
   * Its letters lean.
   */
  slant: boolean;
}
/**
 * The answer of POST /api/search to words. It goes to who asked and is kept nowhere under those words.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireFound".
 */
export interface WireFound {
  found: {
    kind: "song" | "album" | "artist" | "playlist";
    uri: string;
    title: string;
    /**
     * The artists. Left out: it has none, or it is a playlist.
     */
    by?: string;
    explicit?: boolean;
  }[];
}
/**
 * POST /api/fonts: has a font from Google fetched into the library. The answer is WireAddedFile, with the name of its first file.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireGetFont".
 */
export interface WireGetFont {
  /**
   * Its name there, as the list has it that comes with the app.
   */
  google: string;
}
/**
 * The body of PUT /api/displays/{id}/screen.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireGiveScreen".
 */
export interface WireGiveScreen {
  screen?: PartName;
}
/**
 * The answer to POST /api/files/themes/{id}/guide: the folder of the theme, with a guide for an agent in it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireGuide".
 */
export interface WireGuide {
  /**
   * Its whole path.
   */
  folder: string;
  /**
   * There was an AGENTS.md that Sidegrid didn't write: the whole path of where it is now. Left out when there was none.
   */
  aside?: string;
}
/**
 * What GET /api/history?name=cpu.load&span=60 answers: the readings of one value over the last so many minutes. On is 1 and off is 0.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireHistory".
 */
export interface WireHistory {
  name: string;
  /**
   * Where the span begins, in milliseconds since 1970.
   */
  from: number;
  /**
   * Where it ends: the server's time now.
   */
  to: number;
  /**
   * How many milliseconds one point stands for.
   */
  step: number;
  /**
   * In the order of time, each with when it begins, and the lowest, the mean and the highest in it. A point with three nulls is a gap: nothing was read from there to the next point.
   *
   * @maxItems 600
   */
  points: [number | null, number | null, number | null, number | null][];
  /**
   * The lowest in the whole span, for @min. Null when there are no readings.
   */
  min: number | null;
  mean: number | null;
  max: number | null;
  /**
   * With &above=80, and a span of at most a day: for how many seconds it was above that. Times without a reading count for nothing. Left out when there are no readings.
   */
  above?: number;
}
/**
 * What is in a package.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireInside".
 */
export interface WireInside {
  /**
   * It brings a source of data.
   */
  plugin: boolean;
  /**
   * Its widgets.
   */
  widgets: WireInsideOne[];
  /**
   * Its themes.
   */
  themes: WireInsideOne[];
  /**
   * Its screens. They are used as copies.
   */
  screens: WireInsideOne[];
}
/**
 * One of them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireInsideOne".
 */
export interface WireInsideOne {
  id: string;
  title: string;
}
/**
 * POST /api/package-offers/<offer>.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireInstall".
 */
export interface WireInstall {
  /**
   * The user said yes to what it may do.
   */
  yes: boolean;
  /**
   * Whether what an earlier package of its name kept goes. Only when the offer has "kept"; left out, it goes as that says.
   */
  delete?: boolean;
}
/**
 * The body of POST /api/monitors/kept: remembers how the monitors are now.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireKeepMonitors".
 */
export interface WireKeepMonitors {
  /**
   * What the user calls it.
   */
  title: string;
}
/**
 * The answer to a code that was right.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLetIn".
 */
export interface WireLetIn {
  /**
   * Of the display or the remote.
   */
  id: string;
}
/**
 * GET /api/library: every file of the user's own, with what uses it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLibrary".
 */
export interface WireLibrary {
  files: WireLibraryFile[];
  /**
   * What can't be read now, so nobody knows which files it uses.
   */
  unsure: WireUse[];
}
export interface WireLibraryFile {
  /**
   * Its name in the folder. A screen names it with mine/ in front, and a font without its ending.
   */
  name: string;
  /**
   * What it is by its bytes, whatever it is called. other: nothing that can be shown.
   */
  kind: "picture" | "icon" | "video" | "font" | "other";
  bytes: number;
  /**
   * When it was written, such as 2026-01-31T18:30:00Z.
   */
  changed?: string;
  width?: number;
  height?: number;
  /**
   * Another one when the file is. Left out: it isn't the library's to delete.
   */
  version?: string;
  /**
   * Every file with this word here has the same bytes. Left out: there is no other one like it.
   */
  same?: string;
  font?: WireLibraryFont;
  /**
   * Why it can't be used, in a sentence.
   */
  problem?: string;
  uses: WireUse[];
  /**
   * Stands for all that a delete has to tell of first, and is given back with it: ?told=. Left out: nothing uses it.
   */
  told?: string;
}
/**
 * What a font says of itself. Of a font with several files only the first is in the list, for all of them.
 */
export interface WireLibraryFont {
  /**
   * What it is called with all its weights. Empty: it does not say.
   */
  family: string;
  /**
   * It was fetched from Google.
   */
  google: boolean;
  faces: WireFontFace[];
  /**
   * Its licence by its name, or what it says itself. Left out: it says nothing.
   */
  licence?: string;
  /**
   * Whose it is, as it says itself.
   */
  by?: string;
  /**
   * Its licence lets it be given to others, so it goes along in a file.
   */
  free: boolean;
  /**
   * The letters it does not have, of those that are needed.
   */
  lacks: string;
}
/**
 * Something of the user's own that uses a file, a value or a connection.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireUse".
 */
export interface WireUse {
  kind:
    | "settings"
    | "displays"
    | "connections"
    | "alerts"
    | "scenes"
    | "screens"
    | "widgets"
    | "pieces"
    | "themes"
    | "changes";
  /**
   * Of the screen, the widget, the shared part or the theme, or of the one alert.
   */
  id?: string;
  /**
   * The name people see.
   */
  title?: string;
  /**
   * Of a screen: the names of the pages that use it. Empty when it is only used on all of them.
   */
  pages?: string[];
  /**
   * Of a screen: it is used on all pages, as its background or what is pinned.
   */
  everywhere?: boolean;
  /**
   * The screen is a template.
   */
  template?: boolean;
  /**
   * Of a screen: the rules for its pages or its island ask for it.
   */
  rules?: boolean;
}
/**
 * What GET /api/live sends, as server-sent events, and what the page sends beside it. Each property is the data of the event of that name. Only changes go out, at most four times a second, with one time for the whole message. A message without changes is the heartbeat, every 10 seconds. The events of a display (page, screen, alert, island, power, setup, asks, pair, reload) come at once, and all but the last two when it connects. The files event is for the app and the studio alone.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLive".
 */
export interface WireLive {
  open?: WireLiveOpen;
  values?: WireLiveValues;
  sources?: WireLiveSources;
  names?: WireLiveNames;
  stale?: WireLiveStale;
  page?: WireLivePage;
  screen?: WireLiveScreen;
  alert?: WireLiveAlert;
  island?: WireLiveIsland;
  power?: WireLivePower;
  setup?: WireLiveSetup;
  pair?: WireLivePair;
  reload?: WireLiveReload;
  name?: WireLiveName;
  failed?: WireLiveFailed;
  asks?: WireLiveAsks;
  files?: WireLiveFiles;
  moved?: WireLiveMoved;
  restored?: WireLiveRestored;
}
/**
 * The first event: who this connection is, for POST /api/live/<connection>/names, and how it speaks. The first values and sources events follow with everything there is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveOpen".
 */
export interface WireLiveOpen {
  connection: string;
  /**
   * The version of this format.
   */
  version: 1;
  /**
   * Milliseconds: the server speaks at least this often, with a message without changes if nothing else. A page that hears nothing for three times this takes the connection for dead.
   */
  every: number;
}
/**
 * Values of the names the page asked for.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveValues".
 */
export interface WireLiveValues {
  /**
   * The server's time when the message was made, in milliseconds since 1970. Every value in it is as current as this, except those in late.
   */
  at: number;
  /**
   * true: everything there is now. The page drops what it had and keeps only this. The first message, and the first after a connection came back. false or left out: the names in set are put in beside what the page has. After a names request, the names that are new come in one message with full false and set whole.
   */
  full?: boolean;
  /**
   * Name and value. Null is empty: not known, or too old. A list is its whole list: an array of rows, each an object of its fields.
   */
  set?: {
    [k: string]: unknown;
  };
  /**
   * For a list that the page has already (it was in set before): what changed, by the name of the list. The page puts it together like this: take the rows it has by the field key; remove those in gone; put each row of set in by its key, a whole row replacing the one with that key; then, if order is there, the list is the rows in that order (a key that is in order and has no row is left out), else the rows keep their places and new ones come last. Keys are compared as text. Rows for a list that the page does not have, or that is null, are left alone until the list comes whole. A message has either rows or set for a name, never both.
   */
  rows?: {
    [k: string]: WireRows;
  };
  /**
   * For a value that was read before at (the source stopped): the time it was read.
   */
  late?: {
    [k: string]: number;
  };
}
export interface WireRows {
  /**
   * The field that names a row.
   */
  key: string;
  /**
   * Rows that are new or changed, by the value of their key.
   */
  set?: {
    [k: string]: {};
  };
  /**
   * Keys of rows that are no more.
   */
  gone?: string[];
  /**
   * All keys in their order. Only when the order changed, or rows came or went and the order is not the old one.
   */
  order?: string[];
}
/**
 * How the sources are doing.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveSources".
 */
export interface WireLiveSources {
  /**
   * The server's time, in milliseconds since 1970.
   */
  at: number;
  /**
   * Every source there is, as with values.
   */
  full?: boolean;
  /**
   * By the id of the source.
   */
  sources: {
    [k: string]: WireSourceState;
  };
}
export interface WireSourceState {
  state: "waiting" | "ok" | "stopped";
  /**
   * With stopped: the cause in one word that stays the same.
   */
  code?: string;
  /**
   * With stopped: a sentence for a person.
   */
  say?: string;
  /**
   * With ok: what is worth knowing, such as the units that are not known.
   */
  note?: string;
}
/**
 * The body of POST /api/live/<connection>/names: which values the page wants, instead of what it wanted. The server takes a request only when seq is higher than the last it took, and answers 204; 409 with the seq it has (WireLiveStale), when the page should send again with a higher one; 422 with a sentence (WireError) when the names cannot be. The page sends it again after an error, waiting longer each time.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveNames".
 */
export interface WireLiveNames {
  /**
   * Counts up with every request of one connection.
   */
  seq: number;
  /**
   * @maxItems 2000
   *
   * Items: A name, or a prefix such as sensors.* for every name below it. * alone is all of them.
   */
  names: string[];
}
/**
 * The body of the 409 answer to a names request that came too late.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveStale".
 */
export interface WireLiveStale {
  /**
   * The highest the server has.
   */
  seq: number;
}
/**
 * Which page a display shows.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLivePage".
 */
export interface WireLivePage {
  /**
   * The id of the page that is shown. Empty when there is no screen.
   */
  page: string;
  /**
   * What it comes from.
   */
  why: "start" | "rule" | "touch" | "key" | "alert";
  /**
   * With rule: its id.
   */
  rule?: string;
  /**
   * Until when the rules wait after a touch, in milliseconds since 1970. Left out: they don't.
   */
  waits?: number;
  /**
   * The page is locked: no rule and no finger changes it.
   */
  locked: boolean;
}
/**
 * The screen a display shows, or something it is drawn with, is another one.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveScreen".
 */
export interface WireLiveScreen {
  /**
   * Which screen. Left out: there is none.
   */
  name?: string;
  /**
   * Another one when anything of it changed: then the page reads GET /api/screen again.
   */
  version: string;
}
/**
 * What a display shows of the alerts.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveAlert".
 */
export interface WireLiveAlert {
  show?: WireAlert;
  /**
   * The cards that light up, for every alert that is open.
   */
  lit: WireLit[];
}
/**
 * The one that is shown over the page. Left out: none.
 */
export interface WireAlert {
  /**
   * This time of the alert, for POST /api/seen.
   */
  id: string;
  /**
   * Which alert.
   */
  alert: string;
  title: string;
  severity: Severity;
  text: WireText;
  /**
   * The icon of what it is about. Left out: only the sign of how serious it is.
   */
  icon?: string;
  most?: WireText;
  look: WireAlertLook;
  /**
   * When it began, in milliseconds since 1970.
   */
  since: number;
  /**
   * Milliseconds it is still shown. Left out: until somebody has seen it.
   */
  left?: number;
  /**
   * Somebody tries it out.
   */
  test: boolean;
  /**
   * So many more alerts wait behind this one. Left out: none.
   */
  waiting?: number;
  /**
   * It is the newest of so many of its kind that came while the one before was still there: of the same alert, and of the same program when it is a notification. Left out: the only one.
   */
  count?: number;
}
/**
 * As the alerts file has it, with what is left out filled in.
 */
export interface WireAlertLook {
  style: string;
  at: string;
  behind: string;
  size: string;
  seconds: number;
}
export interface WireLit {
  severity: Severity;
  /**
   * These cards.
   */
  cards?: string[];
  /**
   * The cards that show one of these values.
   */
  values?: string[];
}
/**
 * What the island of a display says.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveIsland".
 */
export interface WireLiveIsland {
  /**
   * Somebody has hidden the island.
   */
  hidden: boolean;
  show?: WireIslandShow;
}
/**
 * Left out: nothing happens, and it shows what it does then.
 */
export interface WireIslandShow {
  /**
   * An alert, or one of the island's own rules.
   */
  from: "alert" | "rule";
  /**
   * Of the alert (for POST /api/seen) or of the rule.
   */
  id: string;
  severity?: Severity;
  text: WireText;
  /**
   * With alert: the icon of what it is about. Left out: only the sign of how serious it is.
   */
  icon?: string;
  /**
   * Since when it is shown, in milliseconds since 1970.
   */
  since: number;
  /**
   * With an alert: so many more wait behind it for the island. Left out: none.
   */
  waiting?: number;
  /**
   * With an alert: as in the event alert. Left out: the only one.
   */
  count?: number;
}
/**
 * How bright a display is.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLivePower".
 */
export interface WireLivePower {
  /**
   * In per cent.
   */
  brightness: number;
  /**
   * It is dimmed because nobody touched it.
   */
  idle: boolean;
}
/**
 * What the display shows over its page while its touch is set up. Without show it isn't.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveSetup".
 */
export interface WireLiveSetup {
  show?: WireShowsSetup;
}
/**
 * What a display shows over its page while its touch is set up in the studio.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireShowsSetup".
 */
export interface WireShowsSetup {
  /**
   * Which question this is. A touch is told with it, so one that was meant for the question before counts for nothing.
   */
  step: string;
  say: string;
  about?: string;
  /**
   * Where the circle is, from the left and from the top, as shares of the page. Left out: there is none.
   *
   * @minItems 2
   * @maxItems 2
   */
  at?: [number, number];
  /**
   * There is a button in place of the circle.
   */
  button?: boolean;
  /**
   * A touchscreen is read over USB for it: the page asks for its fingers, also when the display has none in its settings.
   */
  reads?: boolean;
}
/**
 * The display was sent away: its key is no good any more, and the connection ends.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLivePair".
 */
export interface WireLivePair {}
/**
 * Somebody wants the page to load anew. It is said once, to the pages that are open then.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveReload".
 */
export interface WireLiveReload {}
/**
 * Somebody wants to know which display this is: the page shows its name for some seconds, over everything. It is said once, to the pages that are open then.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveName".
 */
export interface WireLiveName {
  /**
   * What the display is called.
   */
  title: string;
}
/**
 * Something that was touched on this display failed after that touch was answered, such as a long scene. It is said once, to the pages that are open then.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveFailed".
 */
export interface WireLiveFailed {
  /**
   * What failed, and why.
   */
  say: string;
}
/**
 * What coding agents ask now, all of it. Only a display that may answer hears it, on a page that says it shows them: GET /api/live?asks=1. As long as no such page is open, agents ask at the PC at once. One that is gone for a few seconds is waited for.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveAsks".
 */
export interface WireLiveAsks {
  asks: WireLiveAsk[];
}
export interface WireLiveAsk {
  /**
   * For POST /api/answer.
   */
  id: string;
  agent: string;
  project?: string;
  tool: string;
  /**
   * All that the tool is given. Each is shown by itself, whole and as text, so none can pass for another. A character that isn't seen is written as its code, such as \u{202e}, and a line break as ⏎. The page keeps each in a box of its own that cuts what sticks out, and writes it from left to right whatever its letters are.
   */
  fields: WireLiveAskField[];
  /**
   * How long it can still be answered, in milliseconds.
   */
  left: number;
}
export interface WireLiveAskField {
  name: string;
  text: string;
}
/**
 * The files that are others now, whoever changed them: this window, another one, an editor or an install. Only the app and the studio hear it, never a display. What changed before the open event isn't said, so a page reads its files after that one.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveFiles".
 */
export interface WireLiveFiles {
  /**
   * @minItems 1
   */
  files: [WireChanged, ...WireChanged[]];
}
export interface WireChanged {
  /**
   * packages: one was installed, changed or taken away, and with it all it brings.
   */
  kind:
    | "settings"
    | "displays"
    | "connections"
    | "alerts"
    | "scenes"
    | "library"
    | "screens"
    | "widgets"
    | "pieces"
    | "themes"
    | "changes"
    | "packages";
  /**
   * As GET /api/files/<kind> has it, or the id of the package. Left out for the kinds there is one of.
   */
  id?: string;
  /**
   * The file beside the document, such as view.js or files/desk.webp. Left out: it is the document itself.
   */
  file?: string;
  /**
   * The version it has now. Of a document it is the one a save is answered with, so whoever saved it knows its own. A window can hear of its own save just before its PUT is answered. Left out: it is gone.
   */
  version?: string;
}
/**
 * The server listens at another port from now on, and soon no more at the one this connection came by. A page goes to the new one, wherever it was before. Every page hears it, a display's too, and one that connects at the old port hears only that.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveMoved".
 */
export interface WireLiveMoved {
  from: number;
  to: number;
}
/**
 * A backup was put back: every file can be another one now, and a change that wasn't saved before isn't for what is there. Only the app and the studio hear it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLiveRestored".
 */
export interface WireLiveRestored {}
/**
 * GET /api/logs/server and GET /api/logs/app: the last lines that the server or the app wrote down.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLog".
 */
export interface WireLog {
  /**
   * The oldest first, each with its time in front.
   */
  lines: string[];
}
/**
 * The body of POST /api/starts/look: whether this file could be started from a key. Nothing is started.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLookAtProgram".
 */
export interface WireLookAtProgram {
  /**
   * The whole path of the program.
   */
  run: string;
}
/**
 * POST /api/send/look: puts together what would be sent, and says what is in it and what happens then. Nothing is sent.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireLookAtSend".
 */
export interface WireLookAtSend {
  kind: "widget" | "theme" | "screen" | "package";
  /**
   * mine/load, or the id of a package that was installed from a folder.
   */
  name: string;
  /**
   * The second half of its name on Themely. What stands before it is the author's.
   */
  short: string;
  title: string;
  about: string;
  license: string;
  /**
   * @maxItems 100
   */
  credits: string[];
  version: string;
  /**
   * What is new in it, for whoever has it already.
   */
  changes: string;
  /**
   * The author said that it is the next version of what Themely has by this name. Asked for with the code send-next when this PC doesn't know that.
   */
  next?: boolean;
  /**
   * The choices its author says yes to, by their ids. What isn't here is left out.
   *
   * @maxItems 500
   */
  chosen?: {
    id: string;
    /**
     * Who made it, and its licence. Left out: the author did.
     */
    by?: string;
  }[];
}
/**
 * POST /api/files/<kind>/<id>/copy: makes a screen, a widget or a theme of the user's own from another one, with all its files. Answered as a save is, and refused when there is one with this id.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMakeCopy".
 */
export interface WireMakeCopy {
  /**
   * What is copied: sidegrid/starter, f3nn3x.proxmox/rack or mine/desk.
   */
  from: string;
  /**
   * What people see. Left out: as it was.
   */
  title?: string;
  size?: WireCopySize;
  /**
   * For a screen of a package: which connection it shows of a kind, by the package and its kind as a connection says it, such as f3nn3x.proxmox/server, or by the source of Sidegrid's own, such as weather. Left out: the only one of that kind. A card gets one when the kind it reads can be told (the plugin has one kind, or the widget's commands are all for one); for the rest, the one that was named, if one alone was named for that package. Otherwise it has none yet.
   */
  connections?: {
    [k: string]: Id;
  };
  /**
   * The same for single pages, by their ids, where they show another one than the rest of the screen. Left out: every page as connections says.
   */
  pages?: {
    [k: string]: {
      [k: string]: Id;
    };
  };
  /**
   * The alerts that go with a screen of a package are added to the user's, each switched off that needs something that isn't here. When that can't be done the screen is made all the same, and the refusal has the code alerts. Left out: false.
   */
  alerts?: boolean;
}
/**
 * For a screen: the display it is for. Left out: as it was.
 */
export interface WireCopySize {
  /**
   * In px.
   */
  width: number;
  /**
   * In px.
   */
  height: number;
}
/**
 * POST /api/export: puts a screen, a page, a theme or a widget of the user's own into a package, with all of theirs that it uses.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMakeExport".
 */
export interface WireMakeExport {
  kind: "screen" | "theme" | "widget";
  /**
   * As a screen names it: mine/desk, or sidegrid/classic for a theme with the user's changes.
   */
  name: string;
  page?: Id;
  /**
   * Which alerts go with a screen or a page. own: those that name it, or a page or a card in it. all: every one. Left out: none. The programs that one about notifications is for never go.
   */
  alerts?: "own" | "all";
  /**
   * What people see. Left out: as it is called.
   */
  title?: string;
  /**
   * Who made it, as the user wants it said. Left out: nobody is named.
   */
  author?: string;
}
/**
 * GET /api/market: the packages on Themely, as they were heard of last. It is asked again when that was more than a minute ago, and with ?now=true always. POST /api/market/<id>/offer gets one with what it needs, and answers as POST /api/packages does.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMarket".
 */
export interface WireMarket {
  packages: WireMarketPackage[];
  /**
   * When this was heard, in milliseconds since 1970. Left out: never.
   */
  asked?: number;
  /**
   * Why Themely couldn't be asked now, or isn't believed, in a sentence. What is here is from before then.
   */
  say?: string;
  /**
   * The list is past its date, so nothing can be installed from it.
   */
  old: boolean;
}
export interface WireMarketPackage {
  id: string;
  title: string;
  /**
   * The account on Themely that it is from: the first part of its id.
   */
  publisher: string;
  /**
   * Themely knows who that is.
   */
  verified: boolean;
  /**
   * What lies in it: plugin, widgets, themes, screens.
   */
  kinds: string[];
  /**
   * The newest that works with the Sidegrid that runs, or the newest there is when none does.
   */
  version: string;
  /**
   * The version of Sidegrid it needs, when the one that runs is older. Left out: it can be installed.
   */
  sidegrid?: string;
  /**
   * It can be tried before it is installed, with POST /api/market/<id>/try. Left out: it can't.
   */
  tries?: boolean;
  /**
   * Of its file, in bytes.
   */
  size: number;
  /**
   * A theme in it has something that moves, so it may flash.
   */
  moves: boolean;
  /**
   * What Themely found that it may do. The question before it is installed has what Sidegrid finds itself.
   */
  may: WireMay[];
  /**
   * The other packages it uses. Those that are missing are installed with it.
   */
  needs: WireMarketNeed[];
  /**
   * Who looked at it.
   */
  reviewed: "program" | "person";
  shown?: WireMarketShown;
}
export interface WireMarketNeed {
  id: string;
  title: string;
  /**
   * The oldest one that works.
   */
  version: string;
}
/**
 * What Themely shows of it. Nobody signed this, and nothing is decided by it.
 */
export interface WireMarketShown {
  /**
   * One or two sentences.
   */
  about: string;
  description: string;
  tags: string[];
  /**
   * Its page on Themely.
   */
  url?: string;
  /**
   * An address on Themely, to be asked for with GET /api/market-picture?address=. So are the pictures.
   */
  icon?: string;
  pictures: string[];
  /**
   * Who made it, by the name they go by there.
   */
  author: string;
  /**
   * Their page on Themely.
   */
  authorUrl?: string;
  price?: WireMarketPrice;
  rating?: WireMarketRating;
  downloads?: number;
  /**
   * When the newest version came.
   */
  released?: string;
  /**
   * What is new in each version, the newest first.
   */
  changes: WireMarketChange[];
}
export interface WireMarketPrice {
  /**
   * In whole units with decimals. 0: it is free.
   */
  amount: number;
  currency: string;
}
/**
 * Left out: nobody gave it stars.
 */
export interface WireMarketRating {
  average: number;
  count: number;
}
export interface WireMarketChange {
  version: string;
  text: string;
  at: string;
}
/**
 * GET /api/market-account: the user's account on Themely, as it was heard of last. With ?now=true Themely is asked what it bought, likes and downloaded. POST /api/market-account/sign-in begins a sign-in with a code, and DELETE /api/market-account signs out: both answer with this. The sign-in itself is in none of them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMarketAccount".
 */
export interface WireMarketAccount {
  /**
   * again: Themely doesn't take the sign-in any more, because it ran out or was taken back there.
   */
  state: "out" | "in" | "again";
  /**
   * The ids of the packages it bought and wasn't paid back for, and of its own that cost something.
   */
  packages: string[];
  /**
   * Those it bought once and has no more, because they were paid back.
   */
  back: string[];
  /**
   * When Themely said so, in milliseconds since 1970. Left out: it didn't yet.
   */
  asked?: number;
  library?: WireMarketLibrary;
  /**
   * true: this sign-in is good, and may not see the library. A new one may.
   */
  noLibrary?: boolean;
  /**
   * Why the last sign-in didn't work, or why it can't be told now what was bought, in a sentence.
   */
  say?: string;
  signIn?: WireMarketSignIn;
}
/**
 * What it marked as a favourite on Themely, and what it downloaded: ids, the newest first. Left out: Themely didn't say it, or this sign-in may not see it.
 */
export interface WireMarketLibrary {
  favorites: string[];
  downloads: string[];
}
/**
 * There while Sidegrid waits for the code to be typed in.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMarketSignIn".
 */
export interface WireMarketSignIn {
  /**
   * What to type in.
   */
  code: string;
  /**
   * Themely's page for it, to open in a browser.
   */
  page: string;
  /**
   * When it runs out, in milliseconds since 1970.
   */
  until: number;
}
/**
 * The answer to POST /api/market/<id>/try: a package that is tried before it is installed. There is one at a time. DELETE at the same address ends it, and so do another one, a restart and a day. GET /api/market-try/<key> answers this again as long as it is there. Its themes are at /api/market-try/<key>/themes/<package>/<theme>, as those that are installed are at /api/themes, and the script of a widget is at /api/market-try/<key>/widgets/<package>/<widget>/view.js.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMarketTry".
 */
export interface WireMarketTry {
  /**
   * Another one each time.
   */
  key: string;
  id: string;
  title: string;
  version: string;
  /**
   * Whose it is on Themely.
   */
  publisher: string;
  themes: WireMarketTryPart[];
  widgets: WireMarketTryPart[];
  /**
   * Only of what is about to be sent.
   */
  screens?: WireMarketTryPart[];
}
/**
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMarketTryPart".
 */
export interface WireMarketTryPart {
  /**
   * As a screen would name it, once it is installed: f3nn3x.holo/holo.
   */
  name: string;
  /**
   * Its theme.json or widget.json.
   */
  doc: {
    [k: string]: unknown;
  };
}
/**
 * GET /api/market-updates: how the installed packages stand to what is on Themely, by what was heard last. POST looks now, and answers the same while that goes on.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMarketUpdates".
 */
export interface WireMarketUpdates {
  /**
   * A look goes on.
   */
  looking: boolean;
  /**
   * Every package from Themely could be looked at not long ago, and none has a newer version.
   */
  current: boolean;
  /**
   * So many wait for the user, or have failed for more than a day.
   */
  waits: number;
  /**
   * So many are off, because Themely took them back or doesn't vouch for them any more.
   */
  stopped: number;
  /**
   * When Themely was heard last, in milliseconds since 1970. Left out: never.
   */
  asked?: number;
  /**
   * Why the last look didn't go, in a sentence.
   */
  say?: string;
  packages: WireMarketUpdate[];
  /**
   * Those that went in by themselves, the last one first.
   */
  done: WireMarketUpdated[];
}
export interface WireMarketUpdate {
  id: string;
  /**
   * newest: there is none newer. newer: there is, and nobody has tried it. asks: it wants something that the user has to say yes to. account: it costs something, and nobody is signed in. unbought: it costs something, and isn't this account's. failed: it couldn't be put in. later: it needs a newer Sidegrid. gone: Themely doesn't have the package any more. changed: the user changed the files of the one that is here. own: nobody signed the one that is here.
   */
  state: "newest" | "newer" | "asks" | "account" | "unbought" | "failed" | "later" | "gone" | "changed" | "own";
  /**
   * The newer one.
   */
  version?: string;
  /**
   * Why it isn't in, in a sentence.
   */
  say?: string;
}
export interface WireMarketUpdated {
  id: string;
  title: string;
  /**
   * The version that was here.
   */
  before: string;
  version: string;
  /**
   * In milliseconds since 1970.
   */
  at: number;
}
/**
 * GET /api/monitors: the monitors of this PC that are on now.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMonitors".
 */
export interface WireMonitors {
  monitors: WireMonitor[];
  /**
   * Each two that were on at the same time, by their paths in small letters, as far as the app saw them.
   */
  together?: string[][];
  /**
   * Whoever is at this PC is so over Remote Desktop: these are that one's monitors, and those of the PC are away for as long.
   */
  remote?: boolean;
}
export interface WireMonitor {
  /**
   * The name its maker gave it. Empty: Windows knows none.
   */
  title: string;
  /**
   * Windows' own path of it, which no other one has. Empty: Windows doesn't say.
   */
  path: string;
  /**
   * It is the main one.
   */
  main: boolean;
  /**
   * Another one shows the same picture, as with Windows' Duplicate. No window opens on it: it would cover both.
   */
  shared: boolean;
  /**
   * In px, as it stands: one that is turned is higher than it is wide.
   */
  width: number;
  height: number;
}
/**
 * The body of PUT /api/monitors/question: what the app has to say of it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMonitorsAnswer".
 */
export interface WireMonitorsAnswer {
  /**
   * Which question.
   */
  id: number;
  /**
   * What somebody chose. Left out: the question can be seen now, and the time begins.
   */
  keep?: boolean;
}
/**
 * GET /api/monitors/kept: the arrangements of this PC's monitors that the user remembered.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMonitorsKept".
 */
export interface WireMonitorsKept {
  kept: WireArrangement[];
  /**
   * Why nobody knows how the monitors are now. Then nothing can be remembered.
   */
  say?: string;
}
export interface WireArrangement {
  id: string;
  title: string;
  /**
   * The monitors are like this now.
   */
  now: boolean;
  /**
   * The names of those in it that aren't connected now. It can't be put back as long as there are any.
   */
  missing: string[];
  /**
   * Those that are on in it.
   */
  monitors: WireArranged[];
}
export interface WireArranged {
  /**
   * The name its maker gave it. Empty: Windows knows none.
   */
  title: string;
  /**
   * Where it begins, in px. The main one is at 0, 0.
   */
  x: number;
  y: number;
  /**
   * In px, as it stands: one that is turned is higher than it is wide.
   */
  width: number;
  height: number;
}
/**
 * GET /api/monitors/question: whether the app is to ask on all monitors if they are to stay like this. It waits a while for one. `?known=` is the one that is shown, and then it waits until that is over.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMonitorsQuestion".
 */
export interface WireMonitorsQuestion {
  question?: WireKeepQuestion;
}
/**
 * Left out: there is none.
 */
export interface WireKeepQuestion {
  id: number;
  /**
   * Without an answer they go back after so many.
   */
  seconds: number;
}
/**
 * Where the server is to listen, and for whom: the body of POST /api/network. It is in the settings after that.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireMove".
 */
export interface WireMove {
  port: number;
  /**
   * Other devices on the network may connect.
   */
  others: boolean;
}
/**
 * GET /api/network, and the answer of POST /api/network: where the server listens now, and for whom.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireNetwork".
 */
export interface WireNetwork {
  port: number;
  /**
   * Other devices on the network may connect.
   */
  others: boolean;
  /**
   * What Windows calls this PC. Other devices reach it by that name. Empty: Windows doesn't say.
   */
  pc: string;
  /**
   * The port when the settings name none.
   */
  usual: number;
  /**
   * Other devices can come by https too, at the same port, once they have the certificate. Left out: they can't.
   */
  secure?: boolean;
  next?: WireMove;
}
/**
 * The answer to POST /api/displays/{id}/window and POST /api/displays/{id}/address. Only the app and the studio on this PC get it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireNewKey".
 */
export interface WireNewKey {
  /**
   * The display's new key. It is told once, and the one before is good for nothing any more.
   */
  key: string;
}
/**
 * The answer to POST /api/packages, with the file of a package or a screen, a theme or a widget by itself, to POST /api/package-folder, and to POST /api/market/<id>/offer: what the user has to know. Nothing is installed yet.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireOffer".
 */
export interface WireOffer {
  /**
   * What to install it by: POST /api/package-offers/<offer>. DELETE lets go of it.
   */
  offer: string;
  /**
   * What the package is called: publisher.name.
   */
  id: string;
  title: string;
  version: string;
  /**
   * Who it says made it.
   */
  author: string;
  about?: string;
  /**
   * Themely signed it.
   */
  signed: boolean;
  /**
   * Whose it is on Themely, by the catalog. Left out: Themely didn't sign it, and there is only what it says itself.
   */
  publisher?: string;
  /**
   * It brings a plugin or a script, and nobody has signed it.
   */
  code: boolean;
  /**
   * A theme in it has something that moves, so it may flash: a loop in a drawing, or an effect.
   */
  moves: boolean;
  /**
   * no: it can go in as it is. yes: the user says yes first. hold: with a hold.
   */
  ask: "no" | "yes" | "hold";
  /**
   * What it may do, the most important first. For a newer one of what is installed: only what is new.
   */
  asks: WireMay[];
  /**
   * What a screen by itself names and this PC doesn't have, so it goes in without it. Left out: nothing.
   */
  left?: WireMay[];
  /**
   * The packages that are installed and use this one, when it changes what they can do.
   */
  others: WireOfferOther[];
  /**
   * The packages from Themely that it needs and that go in with it, before it. Left out: none.
   */
  needed?: WireOfferNeeded[];
  /**
   * It is what is installed here, as somebody has changed it since.
   */
  changed?: boolean;
  before?: WireOfferBefore;
  kept?: WireOfferKept;
  inside: WireInside;
}
export interface WireOfferOther {
  id: string;
  title: string;
  /**
   * What it can do with this one that the user never said yes to. The yes is for this too.
   */
  asks: WireMay[];
  /**
   * false: it doesn't work with this one, and doesn't use it.
   */
  works: boolean;
}
export interface WireOfferNeeded {
  id: string;
  title: string;
  version: string;
  author: string;
  /**
   * Whose it is on Themely, by the catalog.
   */
  publisher: string;
  moves: boolean;
  /**
   * What it may do. For a newer one of what is installed: only what is new. The yes is for this too.
   */
  asks: WireMay[];
  before?: WireOfferNeededBefore;
  kept?: WireOfferNeededKept;
  /**
   * The titles of those that go in after it, and that aren't used with it until they do.
   */
  leaves?: string[];
}
/**
 * What it takes the place of.
 */
export interface WireOfferNeededBefore {
  version: string;
  author: string;
  /**
   * The one that was chosen is older than that.
   */
  older: boolean;
}
/**
 * An earlier package of its name kept something that is still here.
 */
export interface WireOfferNeededKept {
  /**
   * Empty: nobody knows.
   */
  title: string;
  /**
   * Empty: nobody knows.
   */
  author: string;
  /**
   * It goes when this is installed.
   */
  delete: boolean;
}
/**
 * What it takes the place of.
 */
export interface WireOfferBefore {
  version: string;
  author: string;
  /**
   * The one that was chosen is older than that.
   */
  older: boolean;
}
/**
 * An earlier package of its name kept something that is still here. The user says whether that goes.
 */
export interface WireOfferKept {
  /**
   * Empty: nobody knows.
   */
  title: string;
  /**
   * Empty: nobody knows.
   */
  author: string;
  /**
   * What is chosen before the user chooses, and what happens when they don't.
   */
  delete: boolean;
}
/**
 * GET /api/screen: everything a display needs to draw what it shows, and nothing else.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireOwnScreen".
 */
export interface WireOwnScreen {
  /**
   * As the screen event has it.
   */
  version: string;
  /**
   * Left out: there is no screen.
   */
  name?: string;
  /**
   * What the display itself is set to, without its key and without what is only this PC's. Of a panel it only has that there is one, as true.
   */
  display: {
    [k: string]: unknown;
  };
  screen?: Screen;
  /**
   * The widgets on it, by name.
   */
  widgets: {
    [k: string]: unknown;
  };
  /**
   * The view.js of each of those widgets that has one, by the widget's name, as text. Left out: scripts are switched off.
   */
  scripts?: {
    [k: string]: string;
  };
  /**
   * The themes it wears, by name, each with its version. WireTheme has the theme itself.
   */
  themes: {
    [k: string]: string;
  };
  /**
   * What the user changed in those themes, by name.
   */
  changes: {
    [k: string]: unknown;
  };
  /**
   * The widgets and the themes it names that aren't there, by name, and the screen the display was given when that isn't: their package can't be used, or has them no more.
   */
  gone: string[];
  /**
   * The packages of what is gone that can't be used, by id. missing: it isn't installed. changed: its files were changed. busy: another program holds them. unfit: the package the screen is from doesn't work with the version that is here. pulled: Themely took this version back. unvouched: Themely's word for it doesn't hold any more.
   */
  lacks: {
    [k: string]: WireLack;
  };
  /**
   * The values it may ask for. A part that is only known while it runs is a *.
   */
  values: string[];
  /**
   * The connections of plugins its cards can show, in the user's order. Left out: none.
   */
  connections?: WireShownConnection[];
  /**
   * The commands a touch on it can send, by name. A connection that is only known while it runs is a *. Left out: none.
   */
  commands?: {
    [k: string]: WireCommand;
  };
  /**
   * Where on the user's own network a web page may be from, as origins. Left out: nowhere.
   */
  frames?: string[];
  /**
   * The page came by http, and could have come by https at the same address. Left out: not so.
   */
  secure?: boolean;
  units: WireUnits;
}
export interface WireShownConnection {
  id: string;
  /**
   * What the user calls it.
   */
  name: string;
  /**
   * What stands before its id in the names of its values, such as pkg.f3nn3x.proxmox.
   */
  of: string;
}
export interface WireCommand {
  /**
   * What it does, as on a key.
   */
  title: string;
  /**
   * It has to be held, or touched twice. The server refuses it otherwise.
   */
  confirm?: "hold" | "twice";
  /**
   * What is said after the first of two touches, instead of Tap again to confirm. A name from with in braces is what the touch gives.
   */
  ask?: string;
  /**
   * What is said once it is done.
   */
  tells?: string;
  /**
   * What it needs to know, and of which type.
   */
  with?: {
    [k: string]: "text" | "number" | "bool";
  };
}
/**
 * How numbers and times are written, as the settings have it. What they leave to Windows is filled in.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireUnits".
 */
export interface WireUnits {
  temperature: "C" | "F";
  wind: "m/s" | "km/h" | "mph" | "kn";
  /**
   * How speeds over the network are written. Left out: B/s.
   */
  network?: "B/s" | "bit/s";
  clock: "24" | "12";
  /**
   * Whether a clock shows seconds.
   */
  showSeconds: boolean;
  /**
   * The language dates are written in, such as en-GB.
   */
  date: string;
  /**
   * The language of the PC, such as nb-NO, whatever is chosen for dates. Keys to type with follow it.
   */
  language?: string;
}
/**
 * POST /api/package-folder: a package that is a folder on this PC.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePackageFolder".
 */
export interface WirePackageFolder {
  /**
   * Its whole path.
   */
  folder: string;
}
/**
 * GET /api/packages: what is installed.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePackages".
 */
export interface WirePackages {
  packages: WirePackage[];
  /**
   * The list of them can't be read, so none is used: why, in a sentence. POST /api/package-list starts with an empty one.
   */
  broken?: string;
}
export interface WirePackage {
  id: string;
  title: string;
  /**
   * Empty: nobody knows.
   */
  version: string;
  /**
   * Empty: nobody knows.
   */
  author: string;
  /**
   * An SPDX name, or "All rights reserved", as its file has it. Left out: its files aren't here.
   */
  license?: string;
  /**
   * Fonts and pictures in it that others made, each with its licence. Left out: it names none.
   */
  credits?: string[];
  /**
   * ok: it is used. missing: it is on the list, and its files aren't here. changed: its files are not what the user said yes to, so it isn't used. pulled: Themely took this version back, so it isn't used. unvouched: Themely's word for it doesn't hold any more, so it isn't used. unknown: its files are here, and it was never installed.
   */
  state: "ok" | "missing" | "changed" | "pulled" | "unvouched" | "unknown";
  /**
   * Why, in a sentence.
   */
  say?: string;
  /**
   * Its plugin has kept something, which can go or stay when the package goes.
   */
  kept: boolean;
  /**
   * What the user said yes to.
   */
  may: WireMay[];
  inside?: WireInside;
  /**
   * Somebody made it with Export, or it was a file by itself: it is from no publisher.
   */
  shared: boolean;
  /**
   * The other packages it uses.
   */
  needs: WirePackageNeed[];
  /**
   * true: it was installed from a folder or a file that nobody signed, so whoever made it can send it to Themely.
   */
  sends?: boolean;
}
export interface WirePackageNeed {
  id: string;
  title: string;
  /**
   * The oldest one that works.
   */
  version: string;
  /**
   * older: the one that is here is too old. changed: it is here and can't be used.
   */
  state: "ok" | "missing" | "older" | "changed";
}
/**
 * The answer to POST /api/pair: what a new display or remote shows, and what it waits with.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePair".
 */
export interface WirePair {
  /**
   * Six letters, to be typed in the studio.
   */
  code: string;
  /**
   * For GET /api/pair, as Authorization: Bearer. Never shown.
   */
  secret: string;
  /**
   * How long the code is good.
   */
  seconds: number;
  /**
   * What this PC is called.
   */
  pc: string;
}
/**
 * The answer to GET /api/pair: 202 while nobody has typed the code, and 200 once, with the key.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePaired".
 */
export interface WirePaired {
  /**
   * What it was let in as.
   */
  as: "display" | "remote" | "editor";
  /**
   * Its id.
   */
  id: string;
  /**
   * What it shows with every request, as Authorization: Bearer. It is given once and kept nowhere.
   */
  key: string;
}
/**
 * The body of POST /api/displays/pair, POST /api/remotes/pair and POST /api/editors/pair: the code that a display, a remote or another PC shows.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePairing".
 */
export interface WirePairing {
  /**
   * Six letters, in any case.
   */
  code: string;
  display?: Id;
  title?: string;
  screen?: PartName;
  /**
   * true: a remote may read values, but never private ones.
   */
  reads?: boolean;
}
/**
 * GET /api/panel: what the touchscreen of a display says that Sidegrid reads over USB, as server-sent events without a name. Only for a page on this PC with that display's key. Each has a state, or fingers with a time. When there is nothing to say, a line that begins with a colon says that the connection is still there.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePanel".
 */
export interface WirePanel {
  /**
   * With each one, also the same again, every finger there was is gone without having gone up. missing: it isn't plugged in. wrong: it can't be read. elsewhere: another page has its fingers. That is the one of this display that was opened last, or one of another display whose touch is set up with it. off: Sidegrid reads no touchscreens now, as the settings say.
   */
  state?: "connected" | "missing" | "wrong" | "elsewhere" | "off";
  /**
   * With wrong: a sentence for the user.
   */
  why?: string;
  /**
   * With missing and wrong: since when that has been so, in milliseconds since 1970.
   */
  since?: number;
  /**
   * With a state: of the panel, in px. Left out: the page covers all of it.
   */
  width?: number;
  height?: number;
  /**
   * What fingers did, in that order. Always with ms, and empty where only that is new.
   */
  fingers?: WirePanelFinger[];
  /**
   * With fingers: nothing else was until then, by the same clock. It goes on as long as a finger is there, also one that lies still, and for a moment after.
   */
  ms?: number;
}
export interface WirePanelFinger {
  /**
   * Its number as long as it is there.
   */
  id: number;
  is: "down" | "move" | "up";
  /**
   * From the left, as a share of the panel.
   */
  x: number;
  y: number;
  /**
   * When, by the touchscreen's own clock. How long a finger was there is only known by this: what is said can come late.
   */
  ms: number;
}
/**
 * GET /api/parts: every widget, theme, screen and command there is. Those that come with Sidegrid, those of the packages that can be used, and the user's own.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireParts".
 */
export interface WireParts {
  /**
   * With widget.json as the document.
   */
  widgets: WirePartsPart[];
  /**
   * The shared parts, all of them the user's own, with piece.json as the document. A widget of theirs names them, and what is in them has to be filled in to draw it.
   */
  pieces: WirePartsPart[];
  /**
   * With theme.json as it is written. WireTheme has a theme as a page wears it.
   */
  themes: WirePartsPart[];
  /**
   * With screen.json as the document.
   */
  screens: WirePartsPart[];
  commands: WirePartCommand[];
  units: WireUnits;
  /**
   * Whether the scripts of widgets and effects may run. The app gets a widget's own as GET /api/widgets/<package>/<widget>/view.js.
   */
  scripts: boolean;
}
/**
 * One widget, theme or screen.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePartsPart".
 */
export interface WirePartsPart {
  /**
   * As a screen names it: sidegrid/cpu, f3nn3x.proxmox/node or mine/desk.
   */
  name: string;
  /**
   * Another one when it is. For one of the user's own it is the version of its document, which a save says it was made from. Left out: another program holds the file.
   */
  version?: string;
  /**
   * The document itself. Left out: it can't be used now.
   */
  doc?: {
    [k: string]: unknown;
  };
  /**
   * What lies beside it, such as view.js, files/desk.webp or fonts/body.woff2.
   */
  files: WirePartFile[];
}
export interface WirePartFile {
  name: string;
  /**
   * Another one when the file is.
   */
  version: string;
}
export interface WirePartCommand {
  /**
   * As an action names it. Of a package it is pkg.f3nn3x.proxmox.*.restart, with the user's connection in the place of the star.
   */
  name: string;
  /**
   * What brings it: a source such as timer, or a package.
   */
  of: string;
  /**
   * The kind of connection it is for, when the package has several.
   */
  connection?: string;
  command: Command1;
}
/**
 * The answer to a picture that was kept.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePicture".
 */
export interface WirePicture {
  /**
   * What a screen calls it: files/ and its name.
   */
  picture: string;
}
/**
 * GET /api/places?name=: the places with this name. It is asked of Open-Meteo.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePlaces".
 */
export interface WirePlaces {
  places: WirePlace[];
}
export interface WirePlace {
  name: string;
  region?: string;
  country?: string;
  latitude: number;
  longitude: number;
  /**
   * Such as Europe/Oslo.
   */
  timezone?: string;
}
/**
 * GET /api/programs: the programs the server has met since it started, such as those that made a sound. Each has an icon.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WirePrograms".
 */
export interface WirePrograms {
  programs: WireProgram[];
}
export interface WireProgram {
  /**
   * What its icon is asked for by.
   */
  id: string;
  /**
   * Where it is. Only the studio on this PC is told.
   */
  run: string;
  title: string;
}
/**
 * The body of PUT /api/remotes/{id}.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRemoteReads".
 */
export interface WireRemoteReads {
  /**
   * Whether it may read values. Never private ones.
   */
  reads: boolean;
}
/**
 * GET /api/remotes: what can control the displays with a key of its own, and the other PCs that may edit.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRemotes".
 */
export interface WireRemotes {
  remotes: WireRemote[];
}
export interface WireRemote {
  id: string;
  title: string;
  /**
   * When it was paired, such as 2026-01-31T18:30:00Z.
   */
  since: string;
  /**
   * It has a live connection now.
   */
  connected: boolean;
  /**
   * It may read values, but never private ones.
   */
  reads: boolean;
  /**
   * It is no remote but another PC that may edit.
   */
  edits: boolean;
  /**
   * The port where its key was good last. The server left that one, or another program had it, so it has to be let in again. Left out: its key is good.
   */
  left?: number;
}
/**
 * The answer to DELETE /api/connections/{id} when there is something left for the user to do. Without that it has no body. It is gone here either way. PUT /api/connections/{id} answers with it too, when the key that was replaced is still good at the service.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRemovedConnection".
 */
export interface WireRemovedConnection {
  /**
   * What, in a sentence.
   */
  say: string;
}
/**
 * GET /api/report: how the server is doing, for whoever helps. Only what is on a list can be in it: no name, address, key or place of the user.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireReport".
 */
export interface WireReport {
  /**
   * Lines of text.
   */
  text: string;
}
/**
 * The answer to a backup that was put back.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRestored".
 */
export interface WireRestored {
  /**
   * Where everything is that it replaced, in the data folder.
   */
  before: string;
  /**
   * The backup that was made of it first.
   */
  backup: string;
}
/**
 * GET /api/rules: how the rules of one of the user's screens stand now, those for its pages and those of its island, and what decides on each display that shows it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRules".
 */
export interface WireRules {
  /**
   * In the order of the file.
   */
  rules: WireRule[];
  /**
   * Each display that shows the screen now.
   */
  displays: WireRulesDisplay[];
  /**
   * The rules of its island, in the order of the file.
   */
  island: WireIslandRule[];
}
export interface WireRule {
  /**
   * As the file has it. One of another version can have more in it, or something else.
   */
  rule: {
    [k: string]: unknown;
  };
  /**
   * It is true now.
   */
  holds: boolean;
  /**
   * Why it is never true. page: it asks for what only a display knows. unread: it can't be read. Left out: it can be true.
   */
  never?: "page" | "unread";
  /**
   * The values it asks for that nobody knows now. Left out: it is never true.
   */
  lacks?: string[];
}
export interface WireRulesDisplay {
  id: string;
  title: string;
  /**
   * How many pages are connected with it now.
   */
  connections: number;
  /**
   * The page that is on it.
   */
  page: string;
  /**
   * The rule that has put its page there, also when another one lies over that now. Left out: none that is there has.
   */
  rule?: string;
  /**
   * The rules that hold.
   */
  holding: WireHolding[];
  /**
   * Its page is locked.
   */
  locked: boolean;
  /**
   * It is set to show one page.
   */
  fixed: boolean;
  /**
   * Rules don't change its page.
   */
  off: boolean;
  /**
   * The server has just started, and its sources haven't said anything yet.
   */
  starts: boolean;
  /**
   * An alert has opened another page over it.
   */
  alert: boolean;
  /**
   * Somebody touched it, so its rules wait until then, in milliseconds since 1970.
   */
  waits?: number;
  tried?: WireTriedPage;
  island: WireIslandStands;
}
export interface WireHolding {
  id: string;
  /**
   * When it has held long enough, in milliseconds since 1970.
   */
  at: number;
}
/**
 * A page that is only tried out on it.
 */
export interface WireTriedPage {
  page: string;
  /**
   * When it goes back by itself, in milliseconds since 1970.
   */
  until: number;
}
/**
 * How its island stands.
 */
export interface WireIslandStands {
  /**
   * There is one on the page that is shown now.
   */
  on: boolean;
  /**
   * Somebody has hidden it.
   */
  hidden: boolean;
  shows?: WireIslandShows;
  /**
   * The rules that hold, and those that were shown.
   */
  rules: WireIslandHolding[];
}
/**
 * What it says now. Left out: nothing happens, or there is none.
 */
export interface WireIslandShows {
  from: "alert" | "rule";
  /**
   * Of the alert (as in open of GET /api/alerts) or of the rule.
   */
  id: string;
}
export interface WireIslandHolding {
  id: string;
  /**
   * Since when it holds, in milliseconds since 1970. Left out: it doesn't, or is only true for a moment.
   */
  since?: number;
  /**
   * When it has held long enough, in milliseconds since 1970.
   */
  at?: number;
  /**
   * It still holds, but was shown for its seconds.
   */
  done: boolean;
  /**
   * When it was last put on this display, in milliseconds since 1970. Left out: not since the server started or the screen came.
   */
  last?: number;
}
export interface WireIslandRule {
  /**
   * As the file has it. One of another version can have more in it, or something else.
   */
  rule: {
    [k: string]: unknown;
  };
  /**
   * It is true now.
   */
  holds: boolean;
  /**
   * Why it is never true. page: it asks for what only a display knows. unread: it can't be read. Left out: it can be true.
   */
  never?: "page" | "unread";
  /**
   * The values it asks for that nobody knows now. Left out: it is never true.
   */
  lacks?: string[];
}
/**
 * GET /api/rust-panel: the address that Rust Panel had last, when that isn't its usual one on this PC. It is kept while the sensors come from another program. Which one they come from is network.data.address in the settings, and nothing here.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRustPanel".
 */
export interface WireRustPanel {
  /**
   * Left out: there is none.
   */
  address?: string;
  /**
   * Rust Panel there gave this PC a key. The key itself is told to nobody.
   */
  paired: boolean;
}
/**
 * The body of PUT /api/rust-panel: where Rust Panel is, before that is chosen in the settings. Refused with the code pair when Rust Panel there wants a code, or another one. A key for another address is forgotten once this one is saved in the settings.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireRustPanelAt".
 */
export interface WireRustPanelAt {
  address: string;
  /**
   * The code that Rust Panel shows there. The server trades it for a key and forgets it.
   */
  code?: string;
}
/**
 * The answer to a write that was done.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSaved".
 */
export interface WireSaved {
  /**
   * The version the document has now. The next write says it was made from this one.
   */
  version: string;
  /**
   * What the checker says about it that is no error.
   */
  findings: WireFinding[];
  /**
   * The document was changed by hand while it was saved: where that text is now, in the data folder. Left out when it was not.
   */
  copy?: string;
  /**
   * The document as it is saved, when it was sent with old names: those have the names of now. Left out otherwise.
   */
  doc?: {};
  /**
   * Of a copy: what the user has to know of it, such as which of its alerts are switched off.
   */
  say?: string;
}
/**
 * The body of POST /api/search: what somebody looks for in Spotify on a display, or what they play of what was found. Only a display can, and only from a card that opens the search.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSearch".
 */
export interface WireSearch {
  /**
   * The card it comes from, by its id on the screen.
   */
  card: string;
  /**
   * The words. Only the first 100 characters count.
   */
  find?: string;
  /**
   * Instead of words: what is to be played, by the uri it was found with.
   */
  play?: string;
}
/**
 * GET /api/secure, and the answer of whatever changes it: https for other devices, and the certificate they need for that.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSecure".
 */
export interface WireSecure {
  /**
   * It is wanted.
   */
  on: boolean;
  /**
   * There is a certificate that can be used now. Other devices also have to be allowed to connect.
   */
  works: boolean;
  /**
   * Why it doesn't work though it is on.
   */
  why?: string;
  certificate?: WireCertificate;
  /**
   * Addresses and names of this PC now that the certificate isn't good for, as it was made before this PC had them. A new one is. Left out: none.
   */
  leftOut?: string[];
  /**
   * Names the user gave this PC that no certificate gets. Left out: none.
   */
  never?: WireNeverInCertificate[];
}
/**
 * The one a device installs. Left out: there is none.
 */
export interface WireCertificate {
  /**
   * SHA-256 of it, in small hexadecimal digits.
   */
  fingerprint: string;
  /**
   * When it runs out, in UTC.
   */
  until: string;
  /**
   * That is within 60 days, or over.
   */
  ends: boolean;
  /**
   * The names of this PC it is good for.
   */
  names: string[];
  /**
   * The networks it is good for, such as 192.168.1.0/24.
   */
  networks: string[];
}
export interface WireNeverInCertificate {
  name: string;
  /**
   * A word alone, which can be the end of addresses on the internet; a name that others have names under; an address and no name; not written as a name; or there are too many.
   */
  why: "word" | "shared" | "address" | "form" | "many";
}
/**
 * PUT /api/secure: whether other devices can come by https.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSecureOn".
 */
export interface WireSecureOn {
  on: boolean;
}
/**
 * That the user has seen a text that was written by hand.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSeen".
 */
export interface WireSeen {
  /**
   * Where the text is, as the status says it.
   */
  copy: string;
}
/**
 * The body of POST /api/seen: somebody has seen this alert.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSeenAlert".
 */
export interface WireSeenAlert {
  /**
   * This time of the alert.
   */
  id: string;
}
/**
 * GET /api/send: whether somebody is signed in on Themely to send packages. It is a sign-in of its own, kept only until Sidegrid closes. With ?now=true Themely is asked who it is. POST /api/send/sign-in begins one with a code, and DELETE /api/send ends it: both answer with this. The sign-in itself is in none of them.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSend".
 */
export interface WireSend {
  state: "out" | "in";
  /**
   * What the name of each of their packages begins with.
   */
  publisher?: string;
  /**
   * What the account needs before it can send anything: to be an author, or to have a publisher name.
   */
  missing?: "author" | "publisher";
  /**
   * Themely's page for what is missing.
   */
  page?: string;
  /**
   * Why the last sign-in didn't work, or is over, in a sentence.
   */
  say?: string;
  signIn?: WireMarketSignIn;
}
/**
 * GET /api/send/about?kind=widget&name=mine/load: what a package of this would say of itself, by what was said of it the last time.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSendAbout".
 */
export interface WireSendAbout {
  /**
   * What it was sent as before. Left out: it never was.
   */
  id?: string;
  /**
   * The second half of its name on Themely, or a suggestion for it.
   */
  short: string;
  title: string;
  /**
   * One or two sentences.
   */
  about: string;
  /**
   * Empty: nobody chose one yet.
   */
  license: string;
  /**
   * Fonts, pictures and code that others made.
   */
  credits: string[];
  /**
   * The next one, or that of the package.
   */
  version: string;
  /**
   * Who the package says it is by: the publisher name, or what its own file says.
   */
  author: string;
  /**
   * true: it is a package with a file of its own that says all this, so it is changed there.
   */
  fixed: boolean;
  last?: WireSent;
}
/**
 * A version that was sent to Themely, and how it stands as far as anybody knows.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSent".
 */
export interface WireSent {
  /**
   * What the package is called.
   */
  id: string;
  title: string;
  version: string;
  /**
   * When it was sent, in milliseconds since 1970.
   */
  at: number;
  /**
   * unknown: the connection broke off while it was sent, so nobody knows yet whether Themely has it. lost: Themely doesn't have it. checking: Themely's program looks at it. person: it waits for somebody there. accepted: it is good, and its author hasn't shown the package to anybody yet. live: everybody can get it.
   */
  state: "unknown" | "lost" | "checking" | "person" | "accepted" | "live" | "refused" | "pulled";
  /**
   * Themely's reason, when it is refused or pulled.
   */
  why?: string;
  /**
   * Its page there, once everybody can see it.
   */
  page?: string;
  /**
   * Where its author adds pictures, a text and a price.
   */
  edit?: string;
}
/**
 * Something on a screen, or in a widget or a theme, that goes to everybody only when its author says yes to it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSendChoice".
 */
export interface WireSendChoice {
  /**
   * The same one as long as it is the same thing.
   */
  id: string;
  kind: "picture" | "video" | "web" | "touch" | "alert";
  /**
   * What it is: the name of the file, the address, what the touch does and with what, or the title of the alert.
   */
  say: string;
  /**
   * Where on the screen it is.
   */
  more?: string;
  /**
   * Whether it is in the file that was looked at.
   */
  goes: boolean;
  /**
   * Where the picture or video is, to look at it.
   */
  from?: string;
  /**
   * What it is called in the screen that is sent.
   */
  file?: string;
}
/**
 * What the author has to know before it is sent.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSendLook".
 */
export interface WireSendLook {
  /**
   * What to send it by: POST /api/send/<look>. It is good until another one is looked at.
   */
  look: string;
  id: string;
  title: string;
  version: string;
  /**
   * Who the package says it is by.
   */
  author: string;
  bytes: number;
  /**
   * What is in it, a sentence each.
   */
  inside: WireMay[];
  /**
   * What was left out, and where or why.
   */
  left: WireMay[];
  /**
   * What goes only when its author says yes to it. Left out: there is nothing of that.
   */
  choices?: WireSendChoice[];
  /**
   * true: it isn't right without a choice that doesn't go. This is how it would be with all of them, and it can't be sent.
   */
  waits?: boolean;
  /**
   * Every text in it that somebody typed, and where it is, to be read before it is sent.
   */
  texts?: WireMay[];
  /**
   * What is still in it that looks like the user's own: what it is, and in which text or file. None of it is taken out.
   */
  own: WireMay[];
  /**
   * Every file, of a package from a folder. It is sent as it is. Left out: Sidegrid put it together.
   */
  files?: string[];
  drawn?: WireMarketTry;
  /**
   * What it may do.
   */
  may: WireMay[];
  /**
   * true: it has code in it, of a data source, a widget or a theme. Left out: it has none.
   */
  code?: boolean;
  /**
   * What the checker has against it. None of it is an error.
   */
  findings: WireFinding[];
  /**
   * true: Themely takes no theme with a warning, so it can't be sent before that is mended.
   */
  stops: boolean;
  /**
   * true: it has a picture, a video or a font in it, so its author has to say that they may share those.
   */
  others: boolean;
  /**
   * Packages it needs that cost something.
   */
  costs: string[];
  /**
   * The version that is there now, which people have. Left out: there is none.
   */
  before?: string;
  /**
   * What happens to it after the checks: it goes live by itself, a person at Themely looks at it first, or nobody can say which. The first two are only said when they are certain, and that a person looks isn't by anything Themely says now.
   */
  goes: "itself" | "person" | "unknown";
  /**
   * Why a person looks at it, or with goes: unknown, why one may. With first and unpublished nobody gets it before its page is published.
   */
  because?: "first" | "unpublished" | "more" | "reworded" | "pulled" | "other";
  /**
   * With because: more. What it may do that the version before can't.
   */
  more: WireMay[];
}
/**
 * POST /api/send/<look>: sends it to Themely, and answers with WireSent.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSendNow".
 */
export interface WireSendNow {
  /**
   * The author said that they made the pictures, videos and fonts in it, or may share them. It has to be true when there are any.
   */
  mine?: boolean;
}
/**
 * GET /api/sensor-programs: the programs that answer with the readings of a PC. One of them is the main one, which the widgets for this PC read.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSensorPrograms".
 */
export interface WireSensorPrograms {
  programs: WireSensorProgram[];
  /**
   * How many values of each program the user's screens, widgets, alerts and gestures use by its own name, whichever is the main one. Left out: none is used, or that can't be read now.
   */
  used?: {
    "rust-panel": number;
    infopanel: number;
  };
}
export interface WireSensorProgram {
  /**
   * Where it answers.
   */
  address: string;
  /**
   * What it says it is, such as Rust Panel. Left out: it doesn't say, or doesn't answer.
   */
  title?: string;
  /**
   * It is the one that is read.
   */
  main: boolean;
  answers: boolean;
}
/**
 * The body of POST /api/sensor-try, which asks once at this address, answers with WireTried and saves nothing.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSensorTry".
 */
export interface WireSensorTry {
  address: string;
}
/**
 * GET /api/sent: the last version of each package that was sent from this PC, the newest first. With ?now=true Themely is asked how they stand, when somebody is signed in to send. With ?id=<package> too, Themely is asked only about that one.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSentAll".
 */
export interface WireSentAll {
  /**
   * All of them.
   */
  sent: WireSent[];
  /**
   * Why it can't be told now how they stand, in a sentence.
   */
  say?: string;
}
/**
 * The body of POST /api/setup: a touch on a display's page while its touch is set up, told once all fingers are gone.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSetupSaid".
 */
export interface WireSetupSaid {
  /**
   * What the display showed.
   */
  step: string;
  /**
   * Where the first finger came down, as shares of the page.
   *
   * @minItems 2
   * @maxItems 2
   */
  at: [number, number];
  /**
   * How many were there at once.
   */
  fingers?: number;
  /**
   * It came over USB, and not from Windows.
   */
  usb?: boolean;
  /**
   * Which touchscreen it was on, by where that is plugged in. The server says it to the studio. What a page says here counts for nothing.
   */
  port?: string;
  /**
   * It pressed the button.
   */
  pressed?: boolean;
  /**
   * How wide and high the page is, in px.
   *
   * @minItems 2
   * @maxItems 2
   */
  size?: [number, number];
}
/**
 * POST /api/shown-by/sidegrid: a window of Sidegrid's takes the place of a panel of Rust Panel, goes on a monitor that was chosen, or takes the place of nothing when Rust Panel took the display over and is gone.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireShowHere".
 */
export interface WireShowHere {
  /**
   * The panel that shows it now. Left out: the display goes back to the monitor it was taken from, whatever Rust Panel has. It is asked first.
   */
  panel?: string;
  /**
   * The display.
   */
  display: string;
  /**
   * The monitor that was chosen for it. Rust Panel is asked first here too, and closes its panel. Without a word about `panel`.
   */
  on?: {
    /**
     * Its name.
     */
    monitor: string;
    /**
     * What Windows calls it.
     */
    path: string;
    /**
     * The displays with a window there, which leave it. The display gets the touchscreen of the first that has one.
     */
    leaves?: string[];
  };
}
/**
 * The body of POST /api/displays/name: a display shows its name for some seconds.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireShowName".
 */
export interface WireShowName {
  display?: Id;
}
/**
 * GET /api/shown-by: the displays that Rust Panel shows on this PC. None when it doesn't run.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireShownBy".
 */
export interface WireShownBy {
  panels: WireShownPanel[];
  /**
   * Rust Panel runs and doesn't say now what it shows, as while a display changes places. Then `panels` is empty and means nothing.
   */
  silent?: boolean;
}
export interface WireShownPanel {
  /**
   * What Rust Panel calls it by.
   */
  panel: string;
  /**
   * The name it has there.
   */
  name: string;
  /**
   * The display it shows.
   */
  display: string;
  /**
   * The name of the monitor it is on. Empty: Windows knows none.
   */
  monitor: string;
  /**
   * Windows' own path of that monitor. Empty: Windows doesn't say.
   */
  path: string;
  /**
   * It covers the whole monitor. Only then a window of Sidegrid's can take its place.
   */
  fills: boolean;
}
/**
 * GET /api/shown-twice: the monitors that show Sidegrid twice, as far as Rust Panel's settings say it.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireShownTwice".
 */
export interface WireShownTwice {
  twice: WireTwice[];
}
export interface WireTwice {
  /**
   * The display that has a window on the monitor.
   */
  window: string;
  /**
   * The one whose page Rust Panel shows on the same monitor. It is open too.
   */
  page: string;
}
/**
 * The answer to POST /api/connections/{id}/sign-in, and to GET while that is on: what the user has to do now. GET /api/connections says when it is done.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSignIn".
 */
export interface WireSignIn {
  /**
   * The service's page to open in a browser. Left out: a program on this PC asks the user.
   */
  page?: string;
  /**
   * What to type in there. Left out: nothing.
   */
  code?: string;
  /**
   * What to do, in a sentence.
   */
  say: string;
}
/**
 * GET /api/displays/{id}/sites: which cards of this display may keep the user signed in, for the app alone.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSites".
 */
export interface WireSites {
  /**
   * The name of the screen that the display shows. Null: none.
   */
  screen: string | null;
  sites: WireSite[];
  /**
   * The origins on the user's own network that web pages may be from, as in network.pages. Never Sidegrid's own.
   */
  pages: string[];
  /**
   * The sites that may keep the user signed in, as in safety.sites. The page of a card stays on these.
   */
  allowed: string[];
}
export interface WireSite {
  /**
   * The page it is on. Left out: it is pinned, and on every page.
   */
  page?: string;
  /**
   * The id of the card.
   */
  card: string;
  /**
   * What it shows.
   */
  address: string;
  /**
   * How large it is drawn, in percent. Left out: 100.
   */
  zoom?: number;
  /**
   * It goes on while nobody sees it. Left out: it is closed after a while.
   */
  runs?: boolean;
  /**
   * Which device the site is told that it is on. Left out: this PC.
   */
  sees?: "iphone" | "android" | "ipad" | "android-tablet" | "tv";
  /**
   * Instead of a device: the user's own text for the name of the browser.
   */
  agent?: string;
}
/**
 * GET /api/starts: what keys started on this PC, and which programs of the list can't be started now.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireStarts".
 */
export interface WireStarts {
  /**
   * The newest first.
   */
  starts: WireStart[];
  /**
   * Why one of the list can't be started now, by its id.
   */
  lacks: {
    [k: string]: string;
  };
}
export interface WireStart {
  /**
   * In milliseconds since 1970.
   */
  at: number;
  /**
   * The id that was asked for.
   */
  program: string;
  /**
   * What it was called. Left out: it wasn't on the list.
   */
  title?: string;
  /**
   * What the display was called. Left out: it was the studio on this PC.
   */
  display?: string;
  /**
   * handed: Windows was given the address of a shop, which starts the game. tried: it was only written down. failed: say says why. off: it is switched off. unknown: it isn't on the list. gone: the game isn't on this PC.
   */
  came: "started" | "handed" | "tried" | "failed" | "off" | "unknown" | "gone";
  say?: string;
}
/**
 * How the server is doing.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireStatus".
 */
export interface WireStatus {
  /**
   * The server's version.
   */
  version: string;
  /**
   * When it started, such as 2026-01-31T18:30:00Z. This and the rest are only told to the app and the studio.
   */
  started?: string;
  data?: WireData;
}
export interface WireData {
  /**
   * Whether the data folder can be written to.
   */
  state: "ok" | "read-only" | "full";
  /**
   * Where it is.
   */
  folder: string;
  /**
   * What the user should know, each in a sentence: a restore that isn't finished, a file that is in use.
   */
  notes: string[];
  backup?: WireBackupTrouble;
  /**
   * Files that could not be used and were put aside, the newest first.
   */
  aside: WireAside[];
  /**
   * Texts that were written by hand while the document was saved, until the user has seen them.
   */
  copies: WireCopy[];
  /**
   * Files that a later Sidegrid saved and this one can't read. They stay as they are.
   */
  later: WireLater[];
}
/**
 * Why the last backup on a schedule wasn't made, or lacks something. Left out: nothing is wrong with them.
 */
export interface WireBackupTrouble {
  /**
   * Since when, in seconds since 1970. Another moment is another trouble: there was a good one in between.
   */
  since: number;
  /**
   * What it is and what happens now, in sentences.
   */
  say: string;
}
export interface WireAside {
  /**
   * Where it was in the data folder.
   */
  file: string;
  /**
   * What was wrong with it.
   */
  why: string;
  /**
   * Where it is now, in the data folder.
   */
  now: string;
}
export interface WireCopy {
  /**
   * The document it was written to.
   */
  file: string;
  /**
   * Where the text is now, in the data folder.
   */
  now: string;
}
export interface WireLater {
  /**
   * Where it is in the data folder.
   */
  file: string;
  /**
   * The version that saved it, or what it needs. Left out when it doesn't say.
   */
  by?: string;
}
/**
 * The body of POST /api/stream: a clip or a stream that a value names, for an element that can't send a key. The answer is a WireStreamAddress.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireStream".
 */
export interface WireStream {
  /**
   * The last part of the address that the value has.
   */
  picture: string;
}
/**
 * The answer to POST /api/stream: where this one clip or stream is for the next minute, for this display alone.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireStreamAddress".
 */
export interface WireStreamAddress {
  /**
   * Without any other key. What has begun by then goes on.
   */
  address: string;
}
/**
 * The body of PUT /api/agents/limits: whether Codex is asked for its limits. Only while the coding agents are switched on.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSwitchAgentLimits".
 */
export interface WireSwitchAgentLimits {
  on: boolean;
  /**
   * To switch it on: the program that was shown. No other one is started.
   */
  file?: string;
}
/**
 * The body of PUT /api/agents. off: every line of Sidegrid goes out of the files again.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireSwitchAgents".
 */
export interface WireSwitchAgents {
  on: boolean;
  /**
   * Of the answer that was shown. Needed to switch on.
   */
  seen?: string;
  /**
   * Take over from InfoPanel Studio: the lines in old.goes are taken out, and those in old.comes written. Left out: they stay, beside ours. Only when on is true.
   */
  instead?: boolean;
}
/**
 * GET /api/themes/<package>/<theme>?palette=<id>&options=<JSON>: a theme whole, for a display whose screen wears it. Its fonts and pictures are at /api/themes/<package>/<theme>/fonts/<name> and /images/<name>.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTheme".
 */
export interface WireTheme {
  /**
   * As WireOwnScreen has it. Another one when anything of the theme is.
   */
  version: string;
  theme: Theme;
  /**
   * What each option is now.
   */
  options: {
    [k: string]: string | number;
  };
  /**
   * Its drawings by name, each as the checker writes it again.
   */
  drawings: {
    [k: string]: string;
  };
  /**
   * Its icons by name, in the same way.
   */
  icons: {
    [k: string]: string;
  };
  /**
   * The scripts of its effects by file, as text.
   */
  effects: {
    [k: string]: string;
  };
  /**
   * The files in fonts/ that are fonts.
   */
  fonts: string[];
  /**
   * The files in images/ that are pictures.
   */
  images: string[];
  /**
   * What was left out, and why.
   */
  left: string[];
}
/**
 * The body of POST /api/touch: a finger on a display. With nothing in it, the rules wait from now on.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTouch".
 */
export interface WireTouch {
  page?: Id;
  /**
   * A key opened the page, and not a finger that swiped.
   */
  key?: boolean;
  screen?: PartName;
  /**
   * A tap on the mark: the rules don't wait any longer.
   */
  end?: boolean;
}
/**
 * The body of PUT /api/displays/{id}/setup: the studio sets up the touch of a display. It holds for some seconds, so the studio says it again and again, and hears each time what was touched since (WireTouchSetupNow). DELETE ends it, with ?by= as here. Nothing of it is saved.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTouchSetup".
 */
export interface WireTouchSetup {
  show: WireShowsSetup;
  /**
   * Which page of the studio this is, by a name it made up. While another one does it, the answer is a 409 with the code elsewhere.
   */
  by: string;
  /**
   * It does it from now on, also when another one does.
   */
  takes?: boolean;
  /**
   * As the panel of a display: this one is read meanwhile, whatever its settings say. Left out: none is, and what was open is free when the answer comes.
   */
  panel?: {};
  /**
   * Without panel: the touchscreens it can be, by where they are plugged in, as GET /api/touchscreens names them. Those of them that are free, of the first 16, are read at once, as they are, until a finger comes down on one: then only that one is. One that another display has isn't read, whoever asks. Each touch says which one it was on.
   */
  ports?: string[];
}
/**
 * The answer to PUT /api/displays/{id}/setup.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTouchSetupNow".
 */
export interface WireTouchSetupNow {
  /**
   * How many pages of this display are open. Only the one that was opened last hears a touchscreen over USB.
   */
  pages: number;
  /**
   * They are all on other devices than the PC that runs Sidegrid, so none hears a touchscreen over USB.
   */
  far?: boolean;
  /**
   * What was touched since the answer before this one, at the step that is shown.
   */
  touches: WireSetupSaid[];
  /**
   * How the touchscreen is that is read for it, as the server has it. Left out: it isn't known yet, or none is.
   */
  state?: "connected" | "missing" | "wrong";
  /**
   * With wrong: a sentence for the user.
   */
  why?: string;
  /**
   * None is read now, as the settings say.
   */
  off?: boolean;
}
/**
 * GET /api/touchscreens: the touchscreens that are plugged in to this PC over USB, and how those are that displays have.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTouchscreens".
 */
export interface WireTouchscreens {
  touchscreens: WireTouchscreen[];
  /**
   * Those that are read now: a display has a panel, and a page of it is open.
   */
  displays: WirePanelNow[];
  /**
   * None is read now, as the settings say.
   */
  off?: boolean;
}
export interface WireTouchscreen {
  /**
   * Where it is plugged in, as the panel of a display names it.
   */
  port: string;
  /**
   * What it calls itself. Left out: nothing.
   */
  title?: string;
  /**
   * Its numbers, such as 222A:0001.
   */
  usb: string;
  /**
   * The driver it has. Left out: Windows doesn't say.
   */
  driver?: string;
  /**
   * It has the driver that lets Sidegrid read it. Otherwise Windows handles it.
   */
  ready: boolean;
  /**
   * Only a part of it has that driver. Sidegrid can't read it that way, and it can be given back to Windows.
   */
  part?: boolean;
  /**
   * Windows said that it is a touchscreen, or a display was set up with it. Without that it can be another device that got the driver by mistake.
   */
  known?: boolean;
}
export interface WirePanelNow {
  /**
   * The display.
   */
  id: string;
  /**
   * As WirePanel has it. Left out: it isn't known yet.
   */
  state?: "connected" | "missing" | "wrong";
  /**
   * With wrong: a sentence for the user.
   */
  why?: string;
  /**
   * As WirePanel has it.
   */
  since?: number;
}
/**
 * The answer to POST /api/connection-try and POST /api/sensor-try. Nothing is saved.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTried".
 */
export interface WireTried {
  ok: boolean;
  /**
   * What came of it, in a sentence.
   */
  say: string;
  /**
   * The fingerprint of the certificate the server shows, when that is why it isn't asked. The user can accept it.
   */
  certificate?: string;
  /**
   * Rust Panel there wants a code, which it shows on its own PC. PUT /api/rust-panel takes it.
   */
  pairs?: boolean;
}
/**
 * The body of POST /api/rules/try: shows a page on one display for a moment.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTryPage".
 */
export interface WireTryPage {
  display: string;
  show?: WirePageToTry;
}
/**
 * Left out: what is tried out ends.
 */
export interface WirePageToTry {
  /**
   * Such as mine/desk. The display has to show it now.
   */
  screen: string;
  page: string;
}
/**
 * The body of POST /api/connections, PUT /api/connections/{id} and POST /api/connection-try: what was typed.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireTypedConnection".
 */
export interface WireTypedConnection {
  /**
   * What it belongs to: for of its kind.
   */
  for: string;
  id?: Id;
  /**
   * For changing one: the version it was opened with. When it is another one by now, nothing is saved.
   */
  version?: string;
  /**
   * The name people see. Left out: as it was, or the usual one.
   */
  title?: string;
  /**
   * Where it is. A link that is left out stays as it was.
   */
  address?: string;
  /**
   * The fingerprint of the server's own certificate that the user accepts. Left out: the one that was accepted before stays, as long as the address does.
   */
  certificate?: string;
  /**
   * All that is filled in, without secrets.
   */
  fields?: {
    [k: string]: unknown;
  };
  /**
   * The secrets that were typed. One that is left out stays as it was, as long as the address does. An empty one is none any more.
   */
  secrets?: {
    [k: string]: string;
  };
}
/**
 * GET /api/value-uses?name=, GET /api/connections/<id>/uses and GET /api/packages/<id>/uses: what of the user's own shows, reads or does something with a value, with anything of a connection or with anything of a package.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireUses".
 */
export interface WireUses {
  uses: WireUse[];
  /**
   * What can't be read now, so nobody knows what it uses.
   */
  unsure: WireUse[];
}
/**
 * What GET /api/values answers: every value there can be, and where each comes from. What they are now comes over the live connection.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireValueList".
 */
export interface WireValueList {
  sources: WireSource[];
  values: WireValue[];
}
export interface WireSource {
  /**
   * What the values name as their source.
   */
  id: string;
  /**
   * The name people see: the user's own, when there is one.
   */
  title: string;
  /**
   * The name it came with, when title is the user's own.
   */
  given?: string;
  /**
   * The user doesn't want its values offered where one is chosen. Left out: false.
   */
  hidden?: boolean;
  /**
   * What it brings.
   */
  about?: string;
  /**
   * Who reads it, by its id in the sources event of the live connection. Several can have the same one. Left out: nothing reads it on this PC.
   */
  reader?: string;
}
/**
 * A value: what its source.json says of it, or what the source found out while it runs.
 */
export interface WireValue {
  /**
   * Its name, such as cpu.load.
   */
  id: string;
  /**
   * The id of its source.
   */
  source: string;
  /**
   * The name people see: the user's own, when there is one.
   */
  label: string;
  /**
   * The name its source gives it, when label is the user's own.
   */
  given?: string;
  /**
   * A shorter name for tight places. It isn't used when label is the user's own.
   */
  short?: string;
  icon?: IconName;
  type:
    "number" | "text" | "word" | "bool" | "time" | "list" | "series" | "picture" | "video" | "color" | "meter" | "id";
  unit?: Unit;
  /**
   * A unit that Sidegrid doesn't know, as it came. The number is not in a base unit then.
   */
  suffix?: string;
  min?: Bound;
  max?: Bound;
  step?: number | ValueName;
  levels?: Levels;
  format?: ValueFormat;
  /**
   * What each word means.
   */
  states?: {
    [k: string]: StateWord;
  };
  /**
   * What people read for each word.
   */
  map?: {
    [k: string]: string;
  };
  /**
   * A speed over a network, which the user can want in bits.
   */
  network?: boolean;
  together?: "sum" | "max" | "min" | "mean";
  /**
   * Its readings are kept, for GET /api/history.
   */
  history?: boolean;
  /**
   * It can say something personal, such as an appointment.
   */
  private?: boolean;
  key?: Id;
  /**
   * For a list: what each item has.
   */
  fields?: {
    [k: string]: Value;
  };
}
/**
 * GET /api/web-page?address=: whether this web page can be shown in a frame, as it says itself.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireWebPage".
 */
export interface WireWebPage {
  /**
   * It doesn't let itself be shown in a frame. Left out: nobody knows.
   */
  refuses?: boolean;
}
/**
 * PUT /api/windows: the windows for displays that the app has now, which it says again and again.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireWindows".
 */
export interface WireWindows {
  /**
   * The app's process.
   */
  app: number;
  /**
   * Counts up each time this app says it. One that comes after a later one says nothing any more.
   */
  number: number;
  /**
   * @maxItems 100
   */
  windows: WireOpenWindow[];
}
export interface WireOpenWindow {
  /**
   * The display it shows.
   */
  display: string;
  /**
   * It is on its monitor. false: it is hidden until it is known where it belongs.
   */
  seen: boolean;
}
/**
 * The answer to PUT /api/windows.
 *
 * This interface was referenced by `Formats`'s JSON-Schema
 * via the `definition` "WireWindowsAway".
 */
export interface WireWindowsAway {
  /**
   * The displays that may have no window now, as Rust Panel is taking them over. The app closes theirs, and says so when it has.
   */
  away: string[];
}
