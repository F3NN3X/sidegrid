# Widgets

Widgets show values or respond to touch. This guide lists built-in widgets by category and the settings available for each.

Preview widgets with live data in [Widgets](studio:widgets). Select **Add to page** or follow [Add a widget](edit.md#add-a-widget). For titles, colours and other shared settings, see [Change a widget](edit.md#change-a-widget).

## A widget of your own

You can make one from nothing, from one that is there, or from a card: see [A widget of your own](own-widgets.md).

## Widgets from elsewhere

A package can bring widgets that aren't in this list. Choose one under [Widgets](studio:widgets) to see what it is for, which values it reads and which pages it is on. Packages are installed in the [Marketplace](packages.md).

## Music and mixers

- In Now playing, turn off **Playback progress** to hide the bar and times. The visualiser stays visible. For live streams the bar hides automatically, sometimes after about 30 seconds.
- Turn off **Faders** in Wave Link mixer or Volumes to expand the meters.
- Set **Number display** to **Live level** in Wave Link mixer, Volumes or One sound. The maximum is 0 dB. Quiet and Muted replace the number when appropriate. Apps show set volume because Windows doesn't report their live levels.
- Channels in a mix sets how loud each Wave Link channel is in one mix. Wave Link reports no sound level for a channel in one mix, so this widget has no meters.
- To choose the microphone that Windows uses, add Single volume control and set **View** to **Button** and **Button action** to **Select microphone**. The one in use is lit. Windows can keep another one for calls, which then says **For calls**. The one you choose is used for both. A program such as Discord can have a microphone of its own in its settings, and that stays.
- For a wide field that fills up, or for a dial, choose **Filled field** or **Dial** as **Fader** in Single volume control. In Wave Link mixer and Volumes, set **View** to **Upright faders** and choose it as **Fader style**. Turn a dial by sliding a finger along its ring. A tap on it does nothing, so the volume doesn't jump.
- To move a volume with a keyboard or mouse, press Tab until the fader has a frame and use the arrow keys, or turn the wheel over it. **Volume step** sets how far. In a list that scrolls, the wheel scrolls the list.
- For very quiet sound, set **Meter minimum** to as low as -120 dB in Meter bridge or Volumes. Wave Link's own meters end at -60 dB.

## Counts and thresholds

- Status tracker shows how many values are OK, Drives how many are almost full, and Drive health how many are healthy. A value that can't be read, whose reading is old, or that nothing judges is left out of both numbers. In Status tracker, enter the healthy state of a word to have it judged.
- To see how long a value was above a threshold in the last 24 hours, turn on **Time above a threshold** in Lowest and highest, and add each value under **Thresholds**. Choose the value first, then type the threshold in the unit beside the field, such as GB, MB/s or °C. Times when your PC was off don't count.
- Sensors finds every temperature, fan and power reading by itself.
- In GPU, set **View** to **Engines** for the load of 3D, compute, copy, and video decoding and encoding. Engines your sensor app doesn't report aren't shown.

## Your own names for drives

In Drives, add a drive under **Your drives** and enter a name. It is for that widget only.

## Time and weather settings

- **Countdown to a date far away:** turn on **Years and months** in Countdown. More than a month away it shows years, months and days; closer, days, hours and minutes.
- **Weather in Day planner:** turn on **Weather behind events**. The line is the temperature and the bars are the chance of rain, from now on. It needs a [weather location](connections.md) and the **Timeline** view.
- **Wind and sun:** set **View** of Weather to **Wind** for a compass, whose arrow points where the wind blows, or to **Sun** for the path of the sun between sunrise and sunset.

## Status bar and Stream Deck

- **Rounded bar or bar at the screen edge:** set **Shape** of Status bar to **Capsule** or **Flush with screen edge**. For the second, place the card at that edge.
- **Stream Deck key style:** under **Keys** in the Stream Deck widget, choose the frame, key spacing, corners, gloss and press effect. **Theme default** follows the theme.

<!-- made: widgets -->

## Any value

### Lowest and highest

Current readings with lows, averages and highs over the last 24 hours where available. Some readings start when the page opens.

You choose: Values, View, Time above a threshold, Thresholds.

### Status bar

A horizontal or vertical bar with custom content at the start, centre and end.

You choose: Start, Middle, End, Values show, Names above the values, Dividers, Shape, Graph below, Show seconds.

### Status tracker

Recent status by time interval. Green blocks indicate normal readings.

You choose: Values, Minutes.

### Value

One reading as a number, gauge, bar, graph or line.

You choose: Value, Name, Show as, Picture, Name inside the gauge, Value position, Graph duration (minutes).

### Values

Multiple readings in rows, tiles or tiles with a graph.

You choose: Values, View, Tiles per row, Bars, Maximum, Graph duration (minutes), Change over time (minutes).


## This PC

### At a glance

Separate tiles for load, temperature and network speed.

### Batteries

Battery levels for devices such as mice and keyboards. Six views.

You choose: View, Device, Icon, Charge, Percent, Name, Status, Charging bolt, Heading, Devices, Exclude selected devices, Show disconnected devices, Sort by.

### Cores

CPU load, speed, power or voltage per core, as a heatmap or numbers.

You choose: Processor, Show, Numbers, Heatmap colours, Average and busiest core.

### CPU

CPU load, temperature, power and speed with per-core readings.

You choose: Processor, Cores, Cores show, Heatmap colours, Warning temperature, Danger temperature.

### Drive health

Remaining drive life, temperature, power-on hours and data written.

You choose: View, Drive, Drive details.

### Drive speed

Current read and write speeds for all drives combined, each drive or a single drive.

You choose: Drive.

### Drives

Used and free space by drive, as a list, bars, blocks or a single drive.

You choose: View, Drive, Drives, Sort by, File system and capacity, Used space, Your drives.

### Energy used

Energy your PC used today, yesterday and this month, with its cost.

### Fans

Fan speeds with rotating icons.

You choose: View, Maximum fan speed, Animate icons.

### GPU

GPU load, memory, temperatures, power, speed and fan readings.

You choose: View, Graphics card, Outer ring, Inner ring, Warning temperature, Danger temperature.

### Heart rate

Your heart rate from a Bluetooth strap or watch, as a number, a gauge and a graph.

You choose: Gauge, Graph, Minutes in the graph, Lowest, average and highest.

### History

A graph of one value. Touch a tile to see another.

You choose: Minutes.

### Memory

Memory usage, history and page file activity.

You choose: View.

### Network

Current download and upload speeds, history and totals since startup.

You choose: Adapter, Graph, Download and upload.

### Network adapters

Network speed and optional addresses for each adapter.

You choose: Show disconnected adapters, Hide addresses, Hardware details.

### PC lights

Color, brightness and profiles for the lights in OpenRGB, all of them or one.

You choose: Lights, Name, Brightness, Colors, Your colors, Off and Give back, Profiles.

### Power

Combined and individual CPU and GPU power use.

You choose: Power supply rating, Lowest, average and highest.

### Processes

Programs using the most CPU or memory, with usage per program.

You choose: View, Sort by, Each row shows, Maximum rows, Total processes, CPU warning threshold.

### Sensors

Every temperature, fan and power reading of this PC, found automatically.

You choose: View, Show, Maximum.

### System

Choose CPU, GPU, memory, drive and network readings for one card and set their order.

You choose: View, Show, Processor, Graphics card, GPU details, Rings, Cores, Heatmap colours, Graphs, Graph duration (minutes), Average and highest, On a small card, Drives, Drive, The drive shows, Network adapter, Network shows, Warning temperature, Danger temperature, CPU label, GPU label, Memory label, GPU memory label, Drives label, Network label.

### Temperatures

All available PC temperatures as bars or gauges, hottest first.

You choose: View, Sort by, Use each part's own limit, Fans, Warning temperature, Danger temperature.

### Uptime

How long the PC has been on.

You choose: Seconds.


## Music and sound

### Call

Who is in your Discord call and who talks, with mute, deafen and leave.

You choose: People, Buttons.

### Channels in a mix

How loud each Wave Link channel is in one mix. The other mixes stay as they are.

You choose: View, Mix, Channels, Volume unit, Tap to mute, Volume step.

### Current track

Track title over cover art. Use Now playing for controls and presets.

### Meter bridge

Live meters for one or more PC outputs and microphones.

You choose: View, Style, Colours, Device, Show, Devices, Include active output, Name, Scale labels, Peak and average (dB), Volume, Show mute status, Meter minimum, Amber threshold, Red threshold, Meter response, Peak hold, Cells, Left and right labels, Each side in dB, Peak indicator, Show audio activity.

### Music from Spotify

What plays in your Spotify on any device, with buttons, Liked Songs, devices and what comes next.

You choose: Cover, Album, Playback progress, Buttons, More buttons.

### Now playing

Track details, cover art, playback progress and touch controls.

You choose: Preset, Cover, Artist, Album, Playback progress, Background, Cover background, Picture, Blur, Covered, Colour intensity, Crop position, Slow movement, Colours, Progress, Visualiser style, Visualiser colours, Progress below visualiser, Times, Time remaining, Buttons, Player name, Animated bars beside title, Bar shape, Smooth line, Glow, Outputs, Microphone, Bars, Peak markers, Sensitivity, Amplify quiet sounds, Bar minimum, Bar maximum, Boost high frequencies, Rise time, Fall time.

### Playlists from Spotify

Your Spotify playlists and Liked Songs. Touch one to look into it, and a song to play from there.

You choose: Number of songs.

### Single volume control

Large fader and mute or solo control for one output, microphone, app or Wave Link source.

You choose: View, Audio source, Button action, Muted count, Channel, Wave Link channel, Wave Link mix, Outputs, Microphones, Name, Icon, Volume in percent, Number display, Fader, Unfilled fader track, Fader labels, Horizontal segments, Volume step.

### Sound

Full-card frequency visualiser for the active or selected audio source.

You choose: View, Style, Shape, Colours, Outputs, Microphone, Bars, Heading with name and peak, Peak markers, Marker colour, Bar spacing, Smooth line, Line thickness, Grows from, Glow, Opacity, Height in silence, Soft edges, Frequency labels, Sensitivity, Amplify quiet sounds, Bar minimum, Bar maximum, Boost high frequencies, Rise time, Fall time, Output names, Track above visualiser.

### Voice channels

The Discord channels you choose, with who is in them, and buttons to join.

You choose: Channels, People, Buttons to join.

### Volumes

Adjust or mute PC outputs, microphones and apps by touch.

You choose: View, Show, Your channels, Include unlisted items, Names, Faders, Volume in percent, Number display, Tap to mute, Sound level, Channel background, Fader style, Icons, Icon by app type, Subtitle, Show live or muted status, Sound level in dB, Unfilled fader track, Fader labels, Channel width, Fader segments, Meter style, Meter colours, Amber threshold, Red threshold, Meter labels, Peak indicator, Meter response, Peak hold, Meter minimum, Meter maximum, Meter scale, Volume step.

### Wave Link levels

Live Wave Link channel meters. Use Wave Link mixer for faders and mute controls.

You choose: Exclude.

### Wave Link mixer

Faders, mute controls and meters for Wave Link channels, mixes and microphones.

You choose: View, Show, Your channels, Your mixes, Include unlisted items, Names, Faders, Volume unit, Number display, Tap to mute, Sound level, Channel background, Fader style, Solo button, Icons, Subtitle, Show live or muted status, Peak level (dB), Unfilled fader track, Fader labels, Channel width, Fader segments, Meter style, Meter colours, Amber threshold, Red threshold, Meter labels, Peak indicator, Meter response, Peak hold, Meter minimum, Meter maximum, Meter scale, Volume step.


## Games

### Achievements

Unlocked achievements and your latest achievement for the current game.

You choose: View.

### Frame rate

Game frame rate, lows, frame times and history.

You choose: View, Graph under the gauge, The graph shows, Graph duration (minutes), Reference line, Also show.

### Frame time

Game frame times with reference lines for target frame rates.

You choose: The graph shows, A line at, Another line at, Custom threshold (ms), Graph duration (minutes).

### Frame times, sorted

Frame time distribution. Bars on the right show slower frames.

You choose: Time range, Reference lines.

### Friends

Steam friends, current games and last online times.

You choose: View, Pictures, In game only, Online only, Last online, Friend count, Sort by.

### Game

Your current or last Steam game, playtime and achievements.

You choose: Picture behind the text, Which picture, Also show.

### Game bottleneck

What limits game performance, including CPU, GPU, memory, temperature and power.

You choose: Temperature of the graphics card, GPU load threshold, CPU load threshold, GPU memory threshold, Minimum duration, The last 5 minutes.

### Game news

The latest headlines about the games you play.

### Game spotlight

Current game over its artwork, with six presets.

You choose: Preset, Background image, Slow background movement, Game logo, Track progress, Visualiser style, Visualiser colours, Figures, News, Also show.

### Games

Games installed on this PC as a wall of covers. Tap one for details and Play.

You choose: Sort by, Show games from, Cover width, Names, On tap.

### Last two weeks

Playtime by game over the last two weeks.

You choose: Average session, Total time per game.

### One game

One installed game with large artwork and a Play button.

You choose: Game, Picture.

### Steam library

Your games, total playtime, recent activity and news.

You choose: News, Bars.

### Steam profile

Steam avatar, status, level and friend count.


## Time and weather

### Agenda

Appointments for the next two weeks, earliest first.

### Calendar

This month's dates, week numbers and next appointment, with optional month navigation.

You choose: View.

### Clock

Local time and date or another time zone, in digital and analogue styles.

You choose: Face, Seconds, Blinking colon, Time zone.

### Day planner

Appointments on a timeline with a current-time marker or a departure board.

You choose: View, Look ahead, Direction, Weather behind events.

### Time rings

Rings show daily and weekly or yearly progress around the clock, plus your next appointment.

You choose: Second ring, Third ring, Inner ring.

### Timer

Tap to start a countdown or alternating focus and break sessions.

You choose: Buttons, Focus rounds, Focus (minutes), Break (minutes), End time.

### Weather

Current weather and hourly and daily forecasts with wind, rain and clear-sky UV index.

You choose: View, Days, Hours, Also show, Colours, Moving sky, Show, Intensity, Speed, Wind, Clouds and fog, Lightning.


## Streaming

### Chat

Recent stream chat with author names and highlighted mentions.

You choose: Chat, Highlight messages containing, Maximum messages, Name colours, Newest at bottom.

### On air

Large OBS or Meld Studio live and recording indicators with elapsed time.

You choose: Program, Elapsed time, With seconds, Status light.

### Stream control

Control scenes, streaming, recording and microphone settings in OBS or Meld Studio.

You choose: Program, Your scenes, Microphone, Microphone level, Save the replay.

### Stream Deck

Use your Stream Deck keys and switch deck pages from this screen.

You choose: Deck, Titles, Pages, Swipe to change page, Frame, Key spacing, Corners, Gloss, When pressed.

### Stream stats

Twitch and YouTube viewers, stream bitrate, frame rate and dropped frames. Bitrate and frames need OBS.

You choose: Program, Viewers, Combined viewers, Over time, Graph duration (minutes).

### Streamer.bot

A button for each action of Streamer.bot that you choose.

You choose: Actions, Buttons per row.

### Twitch buttons

Clip, marker, title and category, ad and shout-out for your own Twitch channel.

You choose: Clip, Marker, Ad, Ad length, Titles and categories, Shout-outs.


## Agents, alerts and services

### Alerts

Current and past alerts and Windows notifications, newest first.

You choose: View, Include past alerts, Maximum.

### Coding agents

Claude Code and Codex sessions, limits and token usage.

You choose: View, Agents, Limits, Sessions, Tokens by day, Models and projects, Limit style, Limit display, Estimated time to limit, Today's token breakdown, Daily view.

### Connection health

Whether your network, the router, the provider or the internet is in trouble. It pings your router and Cloudflare.

You choose: View.

### Data sources

Data sources and connection status.

You choose: View.

### News headlines

The latest headlines from the news sites you choose.

You choose: Feeds.

### Ping

Response times and missed replies for a host such as a router or website.


## Buttons, pictures and pages

### Buttons

Touch buttons for pages, music, Stream Deck keys and streaming controls.

You choose: Buttons, Buttons per row.

### Countdown

Count down to a date or show time since it passed.

You choose: What, When, View, Years and months, When it's over, Seconds.

### Page buttons

One button per page with the current page highlighted.

You choose: Pages, Names, Buttons per row.

### Picture

Show a local or online picture.

You choose: Picture, Image fit, Position, Caption.

### Scenes

A button for each of your scenes, with how it is going.

You choose: Scenes, Names, Buttons per row.

### Web page

Embed a website or an allowed local page.

You choose: Address, Reload interval, Zoom, Full screen button, Reload button, Close full screen, Show in Sidegrid's own browser, Keep running when not shown, Site sees, Browser name.

<!-- end -->
