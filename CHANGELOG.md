# Changelog

All notable changes to Sidegrid, called InfoPanel Studio until 1.4.0-beta.8. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project uses [Semantic Versioning](https://semver.org/). A release takes the section headed with its
version as its notes, so move **Unreleased** under a new `## [X.Y.Z] - YYYY-MM-DD` heading before tagging.

## [Unreleased]

## [1.4.0-beta.9] - 2026-12-20

### Changed

- **Sidegrid's repository is F3NN3X/sidegrid.** It was F3NN3X/InfoPanel.Studio; GitHub sends the old address there, so an installed
  copy still finds its updates. The widget and theme package repositories are F3NN3X/sidegrid-plugins and F3NN3X/sidegrid-themes.
- **InfoPanel Studio is now Sidegrid, by Themely.** The app, the tray, Help and Settings have the new name and icon, and the editor is
  Sidegrid Studio. InfoPanel is still the separate app your sensors can come from, and you still don't need an account.
- **Windows knows it as Sidegrid too.** It installs to `%LOCALAPPDATA%\Sidegrid` as `sidegrid.exe`, from
  `Sidegrid_<version>_x64-setup.exe`, and Installed apps lists it by Themely. Installing it, or updating, takes InfoPanel Studio's place:
  its install folder, uninstall entry and startup entry go, and its Start menu and desktop shortcuts become Sidegrid's. The first start
  copies your settings, screens, logs and Studio's browser data (without its caches) to Sidegrid's folders, checks the copies, and uses
  them; the next start deletes the old folders. Your dashboards are now in `%LOCALAPPDATA%\dev.themely.sidegrid\Dashboard`. If the copy
  fails, Sidegrid says so and doesn't start, and the next start tries again. Windows Firewall and a taskbar pin see a new program: allow
  Sidegrid again if you use it from another device, and pin it again.
- **The coding agents' hooks run `sidegrid-agent.exe`.** Sidegrid rewrites the hooks the earlier helper, `ips-agent.exe`, left, once its
  server runs. Codex asks you to approve the new hooks with `/hooks`.
- **Packages are signed as Sidegrid's.** Packages, theme packs, Themely's reviews, the catalog and the revoke lists are signed over
  `sidegrid …` domains now, so a package signed for InfoPanel Studio has to be signed again. The owner's publishers are `infopanel` and
  `sidegrid`, a code widget imports `sidegrid/widget-sdk`, its editor types are `sidegrid.d.ts` (namespace `Sidegrid`), and Themely's
  sign-in knows the app as `sidegrid`. For publishers: the widget key is `SIDEGRID_WIDGET_KEY` or `~/sidegrid-widgets.key`.
- **The `INFOPANEL_STUDIO_` environment variables start with `SIDEGRID_` now.** For contributors. The old ones are no longer read, so a
  script that sets `INFOPANEL_STUDIO_CONFIG_DIR` for a test run has to set `SIDEGRID_CONFIG_DIR`, or the run uses your own settings.
- **The Rust crates are `sidegrid-server`, `sidegrid-agent`, `sidegrid-package` and `sidegrid-battery`.** For contributors: `cargo -p`
  takes the new names, the checker is `sidegrid-package`, and the `IPS_` variables start with `SIDEGRID_`.
- **Backups and screen files say Sidegrid.** Save backup writes `sidegrid-config.json`, and a saved screen file is a
  `sidegrid-profile`. Backups and screen files an earlier version saved still open, and what Studio kept in your browser (unsaved edits,
  the Gauges view, Widget QA's runs and zoom) moves to its new name the first time you open it. Going back to an earlier version
  afterwards starts it without them.
- **The Stream Deck app lists the app as Sidegrid.** If it trusted the app under its earlier name, it asks once more.
- **The server answers `/api/health` as `sidegrid`.** A script that checks for `infopanel-dashboard` needs the new id. The desktop app
  still knows a server an earlier version started, but an earlier desktop app doesn't know a new one.

### Fixed

- **An edit is no longer refused after a lost answer and a changed setting.** When Studio sent its own save again in between, the next edit
  got "The saved config changed after this page last read it". Nothing was lost, but the edit had to be exported.
- **Studio freezes less while it makes the screens' thumbnails.** It did that in one go a few seconds after you opened Edit. It now pauses
  for your clicks and typing.
- **Studio and the kiosk no longer wait for Google's font server.** They drew nothing until it answered, so a slow connection left a blank
  screen. Geist and Geist Mono now come with the app.
- **An edit made while a widget saves is kept.** In the widget builder, what you changed between pressing Save and "Saved" was taken back
  without a word. It now stays, as an unsaved change.
  "Save a copy" did the same.
- **A theme is checked against every widget on a slow PC too.** The check at import could begin before a widget was drawn, and pass over it.
- **A theme with a glitch effect is no longer refused by chance.** The check at import could look at a number in the moment the theme
  glitched it, and call it cut off. It now waits until the effect is over.
- **Widget QA keeps a new proposal.** For contributors. One that came while an earlier one was being rejected could disappear from the page.

## [1.4.0-beta.8] - 2026-12-17

### Fixed

- **Uploaded files shows the files there are now.** Opened again while an earlier list was still loading, or when the list couldn't be
  read, it could offer files from before, including deleted ones.
- **A save whose answer was lost no longer reads as another editor's.** After a dropped connection, the next edit could be refused with
  "Another editor saved this config". Studio now recognises its own save and goes on, and blames another editor only when it knows.
- **A draft that is already saved is no longer offered.** One left when Studio closed mid-save can be restored.
- **An update cut short no longer costs you the widget package or theme.** At the next start a damaged newer copy could replace the last
  good one. Studio now puts back only a copy it can check, and keeps the others. **Marketplace › Installed** lists those, with
  **Put back** and **Remove**.
- **Packages, themes and recipes that can't be read are no longer shown as none installed.** One package that can't be read doesn't hide the
  others.
- **Removing a folder under test can't delete the installed package.** If another window changed it first, nothing is removed and the list
  is read again.
- **A damaged marketplace record is no longer emptied,** which forgot the versions Themely had pulled. It is now kept, and
  Marketplace offers **Start a new record**.
- **A screen's file holds every image that fits.** It left one out when it was nearly full. The sheet now says which images were too large,
  gone from the server, or couldn't be read, with **Try again**.
- **A gauge stays the right one when you leave Gauges during Save as new.** Coming back showed the old gauge, and **Discard draft** could
  delete the copy just saved. A name typed while it saves is kept too.
- **Sparklines no longer loop back on themselves.** After a pause in the readings, the line could fold over itself near the newest ones.
- **Closing Studio keeps the last alerts and readings more often.** A request that never finished could use up the time Studio has to
  close, and both were lost.
- **Studio says when it can't check for deleted files.** A save that might use one went through without a word. It now offers the same
  choices as for a deleted file: **Try again**, **Save anyway** and **Export**.
- **Themes, recipes and widgets come back by themselves after the server was away.** A screen opened meanwhile could keep the default
  colours, or say a recipe was missing, until it was reloaded. A slow theme no longer holds the screen back for more than 15 seconds: it
  is put on when it arrives.
- **Changing one colour while a theme can't be read no longer saves Classic's other colours with it.** The colour fields wait, with a
  notice, until the theme is there. After an update that was cut short, that is when you put a kept copy back, and open screens then wear
  the theme without a reload. **Save as new theme** waits too.
- **Code widgets stay as you set them when the server can't read their switches.** One that was off could be drawn. If the file itself is
  damaged, they are all off, and the Widgets page says so.
- **Turning a code widget on or off counts at once in that window.** When you did it while Studio was checking its widgets, one you
  turned on could stay off for half a minute, and one you turned off ran a few seconds longer.
- **Exporting a recipe or a code widget stops when one of its files can't be read,** and says so. It made a file without it.
- **Browse themes asks before it removes an imported theme.**
- **Widget QA: Check all takes every size and widget.** For contributors. Started while the page was still loading, it could leave out
  the sizes on your screens and the widgets the server holds.

## [1.4.0-beta.7] - 2026-12-16

### Fixed

- **Installed themes and widgets stay when the server can't list them for a moment.** An error from the server read as "none installed":
  a theme package in use fell back to Classic, and widget packages and imported themes went missing until the next good read. They now stay,
  and Browse themes says when the list couldn't be read, with **Try again**.
- **An alert's hold time starts over when the connection to InfoPanel drops.** It kept counting on the last reading, so an alert could go
  off while InfoPanel was closed. An alert already showing stays.

## [1.4.0-beta.6] - 2026-12-16

### Added

- **Widget QA: several notes per size, and a dev server Claude can read.** For contributors. A size holds several notes
  (**Another note…**), each with its own text, pictures, tweak and fix proposal; a tweak saved on a size with a note is a note of its
  own, and a notes file with them is refused by older versions rather than losing notes. `npm run dev:server` starts the server for
  `npm run dev` with the dev page's notes and pictures, so `qa_inbox`, `qa_resolve` and the page's Confirm see them.
- **Widget QA: a recipe takes notes and accepted findings.** For contributors. A recipe's frames (`recipe:<name>`) can be noted and
  their findings accepted, exported, imported and sent to Claude like a built-in widget's; before, Accept on one did nothing. A notes
  file with a recipe's notes is refused by older versions rather than losing them.
- **Widget QA: pick an element, mark up the frame, add pictures to a note.** For contributors. **Pick** (`p`) names the part under
  the pointer in any frame and the inspector shows its box, styles and, under `npm run dev`, its source file and line (a build never
  carries it). A note written with an element picked is anchored to it; a box and an arrow drawn on the frame are kept as fractions of
  it and, where a picture can be taken, captured with the note as its before image; pictures pasted, dropped or chosen are kept with the
  note and travel with its export and import. Claude's `qa_inbox` brings each of those with the message.
- **Widget QA's Tweak panel saves a note, and watch mode tells what a reload changed.** For contributors. A tweak (font size and
  weight, padding, gap, colour from the worn Look's tokens, hide) draws on one frame without changing its findings, and **Save as a
  note** files it with its diff in words, its changes as the note's `tweak` and its before and after pictures where the page can take them;
  Send to Claude carries it. Under `npm run dev`, when Vite reloads a shown widget's files the page checks its frames again, the strip
  says what changed in one line, and `qa_findings` returns it as `changedSinceReload`. See docs/widget-qa.md.
- **Widget QA's Sizes follow the panel.** For contributors. Instead of 1x1 to 4x2 on any panel, a widget is drawn at px targets per
  shape (a one-line strip, a tile, a wide strip, a column, a box) projected onto the panel's cells, its default size and the sizes it
  has on your screens, each once; a size under its minimum is not checked, and a strip wide enough for one line is checked as one.
  **Classic sizes** (`sizes=classic`, `report.mjs --classic`) keeps the old list.
- **Widget QA gives one finding per cause.** For contributors. The same cut-off or overflow at several sizes is one finding, with the
  edge and amount ("9 px cut off at the bottom"), its element named by part (`CodingAgents › header.value`) and an accepted finding
  marked and left out of the red dot. `report.mjs` lists causes and reads parts. See docs/widget-qa.md.
- **Widget QA's page shows one card per cause and lets you accept it.** For contributors. The Findings list groups the same cut-off
  at several sizes into one card (the element by part name, a button per size), **Accept** writes the `accept:` entries into the notes
  and the **Accepted** chip lists them, Sizes' header names its rule and has the **Classic sizes** switch, a size on your screens
  says "on <screen>", and the widget list's dot, counts and order come from the engine. A Claude proposal shows its proof. See
  docs/widget-qa.md.
- **Claude can see Widget QA's frames.** For contributors. Widget QA opens in your browser; when Claude calls and no Widget QA page is
  open, the app on Windows opens a capture window of its own, never shown, which sleeps after ten minutes unused. `qa_shot` now returns pictures of the frames (taken in that window, or with Playwright under
  `npm run dev`) with the repro command, and `qa_resolve` adds proof: a picture of each frame the note is on and what changed. See
  docs/widget-qa.md.
- **Widget QA reads four more things when asked.** For contributors. Truncated text (under four characters before an ellipsis), tiny
  text (under 10 px), wasted space in a large card and text stacked in a one-line card are now warnings an agent or `report.mjs` can
  read; the page's list does not show them yet. `report.mjs --matrix` (`npm run qa:matrix`) counts them and the overflow kinds per
  panel and widget against a committed baseline. Findings now carry their kind, edges and amount as fields, and `report.mjs` counts
  the frames it checked from the check store. See docs/widget-qa.md.

### Changed

- **Widget QA is no longer in the Studio's sidebar.** For contributors. In debug mode, open it from Settings > Diagnostics.
- **Widget QA has one Copy button.** For contributors. **Copy for Claude** and **Copy all** are one **Copy** with a menu (This
  widget, the default, or Everything); the widget list marks open notes beside its dot and can sort by most findings first. The
  redesign's other target states are drawn at `?qa&design=<scene>` on fixture data, for review.
- **Widgets adapt better to a one-line zone.** System Overview, Clock, Radial Clock Stack, KPI Tiles and Vitals now show the
  readings that fit a one-row zone, measured, and keep a warning or critical one; a tui card in a one-row zone hides its title where the
  widget already names itself.
- **Game Spotlight shows the game in a one-row zone.** A 1x1 or 2x1 zone one short grid row tall drew an empty bar; it now names the game and adds the fps and session time where they fit.
- **Press buttons and the Timer's clock scale smoothly.** The Audio, OBS and Mixer Solo buttons' glyph and the Timer's running clock follow the zone's width, so a large button fills its zone instead of stopping at a fixed size.
- **Widget QA v2 at `?qa` replaces `?widget-qa`.** For contributors. The page draws a widget on a Panel at its real cell sizes, on a
  Screen's page or at a dragged size, and keeps its findings, notes and Check all in one inspector. `?widget-qa` (and `/widget-qa`) now
  redirects to `?qa`, keeping `w`, `look` and `data`, so old links still open; the server gates it as it gates `?qa`. See
  docs/widget-qa.md.

### Fixed

- **An exported screen can always be imported again.** A screen with many images could export a file just over the 5 MB an import takes, with
  no warning. The images now always fit, with the largest left out first, and a screen too big on its own says so and points to the backup.
- **A package, recipe or theme comes back as its newest copy after a crash.** When an interrupted replace left more than one earlier copy of a
  widget package, a restart could put back an older one. A package, recipe or theme you removed no longer returns from such a copy either.
- **Unsaved edits survive a failed save.** When the Studio can't save (the server is stopped or out of reach), it keeps your edits as a
  draft in that browser or app and offers **Restore draft** when it opens again. A save made from an older copy no longer replaces a
  newer one, and a setting changed in Settings is no longer undone by a Studio that was open at the time.
- **Clean up leaves what is still in use.** Images that only a backup or an unsaved draft uses are no longer listed or deleted, and what uses a
  file is checked again when it is deleted. A save that needs a file deleted since is stopped, says where the file is used, and offers
  **Try again**, **Save anyway** and **Export**. A backup made before an update also keeps the canvas files it needs.
- **An edit made while an image-sequence gauge is saving stays unsaved.** It was marked as saved and lost when the editor closed.
- **A display catches up after a failed read.** A kiosk that couldn't read a new layout kept the old one until the next save. It now tries
  again, within seconds at first and then every 30 seconds.
- **Replacing an installed theme is all or nothing.** If importing a theme over an installed one failed part way, both could be gone. The
  installed one now stays until the new one is complete.
- **Marketplace says when an update check fails.** A check where every package failed read "Everything is up to date". It now names the
  package and the reason. A package you removed and then imported from a file no longer gets automatic updates.
- **Temperature alert presets work with Fahrenheit sensors.** They used the Celsius numbers, so they fired far too early. Rules you already
  saved are not changed.
- **An alert's hold time starts over when its sensor goes away.** A single unreadable value neither counts toward the hold nor restarts it.
- **A reading that is gone no longer stays on screen** when it left while the dashboard was changing which sensors it follows.
- **Making a Screen's grid smaller no longer moves a pinned widget over another.** Screen settings refuses the change and names the widget
  in the way, as Edit does.
- **Run setup again opens the setup** in the app or the browser, whichever you use for the Studio, and says so when nothing picked it up.
- **Chat and Steam.** Sending a chat message no longer clears a newer one you are typing, and a failed send says so. Steam Library shows a
  news headline when there is room for it.
- **A picture removed from the Library no longer comes back** as a new upload while it is being deleted.
- **A restarted server lets go of the one before it.** Each in-app server restart (a port or address change, a restart from
  Settings) kept the previous server's config, control, alert, integration and history state in memory, because their change
  notifications held on to each other. They now hold each other weakly and a stop waits until the old server's tasks have
  ended, so a restart, or a start that fails part way, leaves nothing behind.
- **A stop keeps the alerts from its last second.** An alert that fired, or one you dismissed, in the second before the server
  stopped or restarted could be missing from the alert history afterwards. The stop now takes no more alert events, writes
  the history first (for up to 2 seconds) and logs it if that write fails, keeping the previous history file.
- **A damaged settings file is kept, not replaced.** When the app's `settings.json` couldn't be read (UTF-16 from Notepad,
  locked, access denied) or didn't parse, the app wrote its defaults over it, which turned start at login back on and moved
  the server to the default port. It now leaves the file as it is, keeps a checked copy in `settings-recovery\`, runs on
  defaults in memory and keeps the server stopped. Settings opens to show why, at login too, with **Show file**,
  **Show backup** and **Reset to defaults**, which only works while that copy still matches the file and leaves start at
  login as it is. A file another program holds for a moment is tried again for about 2 seconds first.
- **Every widget has a one-line form, or says why not.** Game Spotlight names the game at every one-row size; Menu Bar, Status Bar,
  Timer (running too), Keys, Meter Bridge, OSD Strip, Custom Gauge and the forecast drop by priority in a one-row card; the rail's
  Batteries slot and a tui title on a narrow card draw clean; summary cards drop a label with no room instead of cutting it. Stream
  Deck keys, Custom Gauge rings and System Overview no longer draw text under 10 px, and Stream Control's short scene tiles no longer
  cut their name.
- **Widget QA's pictures and tweaks.** For contributors. A tweak note gets its picture with the tweak drawn under `npm run dev` too, and
  in a browser tab of the desktop app, whose pictures (`qa_shot`, proofs, note pictures) are now taken in Widget QA's window brought to
  the tab's view; pictures no longer show the frame's note pin. The Tweak colour's "The Look's own" puts the Look's colour back, and
  Discard keeps an element's own `!important` styles. The list keeps its order and the shown widget while Check all runs; the picker
  drops its outline off the frames, ignores clicks on menus and toasts over a frame, and its arrow keys pass over hidden parts.
  A picked element's source is the widget's own line,
  not the shared piece that drew it; and a frame with no picture says why.
- **Now Playing keeps asking Windows for its media controls.** When Windows didn't answer at startup, Now Playing stayed
  empty until the app restarted. It now asks again every 5 to 60 seconds and picks up as soon as Windows answers.
- **Widgets draw on one line in a one-row card.** On a short-row panel (such as 1920×550 with 12 rows), values, labels
  and tiles that stacked or were cut off now sit on one line, dropping the least important parts first.
- **The tui Look fits a one-row card.** In a one-row card (such as 42 px on a 1920×550 panel) the tui frame no longer clips
  or stacks the content: the border title is left out there (the card's label stays beside the value) and the padding is
  trimmed to clear the frame.

### Security

- **Widget QA answers only its own server's pages.** `/mcp` and Widget QA's endpoints now refuse a page served by another program on
  this computer (another port), not only one from another site, and the dev server's notes writer takes a write from the page only,
  as the app's does. Widget QA's pictures are capped at 1920 px and 1 MB each, in a 50 MB folder.
- **Widget QA can't be framed by another site.** `?qa` now carries `frame-ancestors 'self'`, as the Studio and Settings
  do, so a page elsewhere can't show it in a frame and trick a click on Confirm or Send to Claude.

## [1.4.0-beta.5] - 2026-12-10

### Added

- **Widget QA: work on one widget at a time.** For contributors. On the `?widget-qa` page, the inspector edits a widget's own
  settings (`ws=`) and its own data (empty or stress, `wdata=`) without touching the other widgets. Focus mode gains a free-size frame
  you resize by dragging its corner. A frame that draws its empty state gets an "empty" badge. Widget packages, recipes and code
  widgets the server holds are drawn after the built-ins. `npm run qa:widget -- <Id>` writes one widget's report, Copy for Claude text
  and screenshots from a Vite dev server, so it needs no build. The demo data now draws FPS Monitor, Frame Pacing, the OSD strip,
  Frame histogram, Day Planner and Custom Gauge with content instead of an empty state. See docs/widget-qa.md.

- **Choose RTSS or PresentMon per FPS widget.** Every widget that reads a frame rate — FPS Monitor (all views), Frame pacing, Frame histogram, the OSD strip, the status bar's FPS items, the game island, Vitals, the GPU and system widgets and Service Health — now has a **Data source** option in its Data tab: **Auto**, **RTSS** or **PresentMon**. The choice is a family, not one API's plugin: RTSS resolves to Rust Panel's or InfoPanel's RTSS plugin, PresentMon to Rust Panel's FPS or InfoPanel's FPS plugin, whichever the active Data API provides, so the same screen works on either API. **Auto** resolves when one family is present; when both are, the card reads neither and says **Pick a data source** (Service Health shows "pick a source") until you choose one; a card never falls back to the other family. Rust Panel's FPS plugin now publishes a `frametime-history` table, so both FPS plugins give the frame-time graphs every frame.

### Fixed

- **Custom Gauge reads on a light card.** On a light card (Matte light, a light Look) its value and ring track drew white on
  white, because the gauge set the dark card's colours on itself. It now takes its card's colours.
- **A sleeping device's low battery stays red.** Device Batteries drew an asleep device's charge in grey, so a sleeping keyboard
  at 12 % showed its warning only in its bar. A low or warning charge now keeps its colour while the device sleeps; only a healthy
  charge turns grey.
- **Custom Gauge no longer cuts off the bottom of its gauge in a large tile.** A roomy tile draws the label under the gauge in larger type, and the gauge left room only for the smaller line, so its last 2 px were clipped. It now measures the label.
- **Widget QA checks every frame as it settles, and fast.** For contributors. The page checked frames one after another, 1.5 s apart, so a long page took minutes to report. It now checks the frames that settle together in one pass. The theme check reads each card's palette only when a worn Look's colours are checked, and reads every card at once, so "Mount every frame" settles in seconds.
- **Notifications' error and warning counts read on every Look.** Under Field Kit and Tape 86, whose chips are dark, the counts kept
  the ink tuned for a light card and read at 2.4:1. They now take the Look's warning and critical colours.
- **Data sources works with a screen reader.** A source's row and a point's row were each read as one button with more
  buttons inside (expand, options, copy, bind), so a screen reader skipped them. Each row now has one button for its name, with
  the actions beside it. A source's expand arrow is easier to hit (24 px). Clicking anywhere on a row still selects it.
- **Widget QA's Theme flags filter is described as it works.** It flags contrast under every Look, Classic and the default skin
  included; the help and docs still said it needed a Look worn.
- **The Marketplace never shows a package kind it doesn't install.** The server already skipped Rust Panel plugins in Themely's catalog (since 1.4.0-beta.4); the Marketplace page now also drops any listing that isn't a widget or a theme, so one that slipped through can't appear under **All** labelled as a widget.
- **Help says "plugin" only for InfoPanel's data-source plugins.** The welcome page now says the widgets and themes you download from the Marketplace use the network, and Problems says widgets that read from an InfoPanel plugin need that plugin enabled. A widget package's id still starts with `plugin.`, a historical prefix that means a widget; the developer docs now explain it.
- **Touch panels no longer blame the driver for a missing touchscreen.** Pair and Set up said "give it the WinUSB driver first" whenever no touchscreen was ready, even when the driver was installed and the touchscreen had simply dropped off USB (a loose cable, or a display that needs a power cycle). They now say so: the driver advice only appears when a touchscreen Windows still owns is plugged in. A panel whose touchscreen goes missing after it was connected says when ("went missing at 23:44: check the display's USB cable"), and the app log records the loss as a warning. Settings › Touch no longer writes a log line for each of its once-a-second status checks, which used to fill the log in about a day and a half.

## [1.4.0-beta.4] - 2026-12-06

### Added

- **Audio widgets read Rust Panel's AudioMeter plugin.** Audio Meter, Meter Bridge, the Visualizer, the Now Playing and Game Spotlight visualisers, the Volume Mixer's and Stream Mixer's level meters and the audio device pickers now show Rust Panel's own AudioMeter plugin (`plugins.RustPanel.AudioMeter`) as well as InfoPanel's Audio Level Meter plugin, whichever your data source runs; a card reads one plugin at a time, Rust Panel's first. A device you picked against one plugin is found again under the other (by its device ID), peak, RMS and peak hold stay in dB and the levels stay in %, and the visualisers draw as many spectrum bands as the plugin sends. A screen or gauge bound to an Audio Level Meter reading shows Rust Panel's matching reading when the bound one is missing (saved screens are not changed), and importing an InfoPanel profile into Rust Panel maps its Audio Level Meter readings to Rust Panel's.
- **Wave Link without a plugin.** The Wave Link, Volume Mixer and Service Health widgets read Elgato Wave Link straight from the app, with no Wave Link plugin for InfoPanel or Rust Panel and on either data source. The app reads your channels, mixes, input devices (gain and mute) and output devices (the mix each plays, its level and mute) from Wave Link itself, with the meters and dB values the widget shows. Service Health says whether Wave Link is up, not answering or not running. The level meters have a stream of their own that carries only the meters that moved and runs only while a Wave Link widget is on screen, so an idle dashboard does no meter work. Screens you bound by hand to `plugins.wavelink-plugin.*` keys keep whatever the data source gives them.
- **FPS widgets read Rust Panel's RTSS plugin.** FPS Monitor, Frame histogram, the OSD strip, the status bar's FPS items, the game island, Vitals, the GPU widgets and Service Health now show Rust Panel's own RTSS plugin (`plugins.RustPanel.RTSS`) as well as InfoPanel's RTSS plugin and the PresentMon FPS plugin, whichever your data source runs; a card reads one plugin at a time, Rust Panel's first, so it never mixes two plugins' numbers. With Rust Panel's plugin the gauge views show the 0.1% low, and the frame-time graph, Frame pacing and Frame histogram draw every frame from its frame-time table instead of one reading a second. A screen or gauge bound to an InfoPanel RTSS or PresentMon reading shows Rust Panel's matching reading when the bound one is missing (saved screens are not changed), and importing an InfoPanel profile into Rust Panel maps its RTSS readings to Rust Panel's.
- **Steam without the plugin.** The Steam widgets (Current Game, Steam Library, Friends, News, Profile, Achievements, Playtime Share and Game Spotlight), Service Health's Steam row and FPS Monitor's island game name read your profile, the game you're playing, your library and recent games, friends, achievements and your games' news from Steam itself; the InfoPanel SteamAPI plugin is no longer needed. Connect it once in **Settings › Connections › Steam**: paste your Steam Web API key (from steamcommunity.com/dev/apikey; it is kept on this PC, sealed for your Windows account, and never shown again) and pick your account, from the Steam app on this PC with one click, with **Sign in through Steam**, or by pasting your profile address. Your game sessions are kept, so the session time, average session and sessions in the last two weeks carry over a restart, and a new **today's playtime** reading counts what you played today. A private game list or friends list is said plainly in Settings instead of failing. Free-to-play games you have played now count in your library, so the game count and total playtime can be higher than the plugin showed. With the plugin installed, a widget reads the plugin's readings whenever Studio holds none of its own (Steam not connected here, the key refused, or no answer from Steam yet), all from one source, never mixing the two. The readings are under `steam.*` for other widgets too; set `STEAM=off` to turn it off.
- **Calendar and Clock without the clock plugin.** The Calendar marks today and counts the week from this device's own clock, so it needs no InfoPanel clock plugin; the Clock already read the device clock and no longer subscribes to the plugin's keys. Screens that still run the plugin keep showing its readings under Other sensors, and nothing else changes.
- **Weather without the plugin.** The Weather widget (every view, including the Forecast view and the quote layout) can now take its readings from the dashboard server's own weather for a place you pick in the widget's options, from Open-Meteo or MET Norway as you choose beside the place; the server fetches only the places your widgets name and the page never calls the provider. A zone that names a place never reads the plugin, even when both report, and shows the source's credit. A zone made before this keeps reading the Yr or OpenWeatherMap plugin until you pick a place, so old screens look the same. Both providers now also give the wind's direction, gusts, pressure and cloud cover, and a forecast day's rain is its total.
- **Weather from MET Norway.** Each place in a weather place list can take its forecast from MET Norway (the Yr data) instead of Open-Meteo, chosen per place; Open-Meteo stays the default and existing places are unchanged. A place now keeps its time zone, so days and hourly times follow daylight saving, and places saved before this get theirs looked up once. The app follows MET's terms: it names itself, waits as long as MET asks between requests, and the widget's credit names the source. MET has no feels-like temperature, so that reading is absent for MET places.
- **Now Playing from Windows.** The Now Playing widget reads what Windows says is playing (Spotify, a browser, any player that shows in the Windows media controls) straight from this PC, with title, artist, album, cover and progress; no InfoPanel Media plugin or Spotify sign-in needed. The plugins still work and take over when Windows has nothing playing. The readings are under `media.*` for other widgets too; set `MEDIA_SESSION=off` to turn it off.
- **Sensor history.** The app keeps the history of the sensors your graphs and alert rules read, so a graph opens drawn with its recent past instead of starting empty after a reload or on a kiosk that just started. The readings are kept per second for 6 hours, per minute for 7 days and per hour after that, in one file in the app's data folder, where a value that doesn't change takes almost no space. **Settings › About › History** shows how much space it takes and clears it with **Clear history**.
- **Marketplace.** A new page in the sidebar for widgets and themes from Themely. Browse and search the catalog, filter by kind, installed or updates, sort by Recommended, Most downloaded, Top rated, Newest or Name, and switch between a list and a grid; the most downloaded have a **Popular** badge and a row of their own. A package's page shows its description, author, price and rating, how Themely reviewed it, its changelog, and what it can do, in words. **Install** lists those permissions first. The app checks Themely's signature on the catalog and on every download itself, and only installs what verifies. The Themely key in this build is themely.dev's current one, pinned for testing and to be replaced before a stable release; with it the app also fetches Themely's list of withdrawn packs and keys.
- **Themes from Themely.** A theme installed from the Marketplace is on the Theme page under **Yours**, marked **From Themely**, and applies to a screen, a page or a widget like any other theme. It is checked with the same rules as an imported pack every time it loads; one Themely pulls, or one changed since it was signed, is not worn, and what wore it goes back to Classic. A theme folder you test from **Marketplace › Developer** shows as **Local folder (testing)** and follows each saved edit. `themes/example` is an example theme package to start from.
- **Widgets that read your own servers.** A widget package can show data from a server of yours, such as Proxmox, a NAS or a media server, and send it commands it declares (start a VM, pause a queue). Its **Connection** section, first on the inspector's Content tab, takes the server's address, a username and an API key or token, with the widget's own setup steps; **Save and test** checks it. The key is kept by the app's server, encrypted for your Windows account, and used only on requests to that address: the widget never sees it. A server with a self-signed certificate can be accepted per connection.
- **Sign-in connections, pictures and connectors.** A widget's connection can sign in with a username and password and keep its session; a widget can show pictures from its server (posters, covers) on the routes it declares; and a widget can bring a small script that runs in the app's server, in a sandbox, to combine or shape what it reads before the widget shows it. None of them ever sees the key.
- **Installed packages and installing from a file.** **Marketplace › Installed** lists every package on this computer, with where it came from (From Themely, Signed by…, Unsigned file, Local folder) or why it is off (Changed since signed, Pulled), what it can do, **Add to screen** and **Remove**. **Install from file…** checks a package `.zip` first and shows what it is, who signed it and what it can do, before anything is installed.
- **Widgets that read SNMP devices.** A widget package can read a switch, a router, a UPS or a NAS over SNMP v2c or v3 (every SNMPv3 security level; MD5, SHA-1 and SHA-2 authentication; DES and AES privacy). Its **Connection** section asks for the device's address and community, or the SNMPv3 user, level, protocols and passphrases, which stay encrypted in the app's server. The widget reads only the OID subtrees its install sheet lists, and never changes the device; an update that reads more asks again. **Test** shows the device's name.
- **Widget options in the inspector.** A widget package's settings, and a recipe's or code widget's options, are now in the inspector under Options, and change the widget on screen as you edit them.
- **Package for Themely.** A folder under test in Marketplace › Developer can be saved as the ZIP Themely takes, after a checklist of what Themely needs, with a link to submit it.
- **Examples to start from.** Marketplace › Developer offers three example packages to download (a widget, one that reads a server, a theme), and `widgets/README.md` walks an author from a first widget to publishing it.
- **A widget package's console.** Its Data tab shows what the widget's code wrote, why it stopped if it did, and how long it takes per step, so an author can see what a widget under test is doing.
- **Recipe widgets as packages.** A widget built from Studio's blocks can be published as a package (`view.recipe`) and installed from Themely or a file like any other.
- **Code widgets are being retired.** A code widget's page on the Widgets page now says so; its author can rebuild it as a widget package, which runs in a sandbox (`docs/code-widgets.md` has the steps).
- **Automatic package updates.** With **Update automatically** on (the default), the app checks Themely a couple of minutes after it starts and every six hours. An update that asks for nothing new installs by itself; one that asks for more waits until you approve it. **Check for updates** and **Update N** are on the page. A version Themely pulls is turned off on every screen, says why, and stays off without a network.
- **Sign in to Themely for paid packages.** The Marketplace shows a code to enter on themely.dev; the sign-in stays on this computer, in a file only you can read, and is used only to download what you bought. **Sign out** forgets it.
- **Test a package before you publish it.** **Marketplace › Developer** loads a package folder from this computer (**Choose folder…** or a path), runs the same checks Themely runs, lists any problem, and shows each saved edit on screen within a few seconds. Installed and test packages are in the **Add** panel with the other widgets. A new guide, `docs/publishing-packages.md`, walks an author from a publisher key to a published, updated package.
- **For contributors: widget packages.** A widget can now be a package (`plugin.<publisher>.<name>`) whose `widget.js` runs in a shared QuickJS worker and draws a checked UI tree with the app's own kit: text, metrics, rings, bars, sparks, icons, images, free markup, a canvas, controls, scoped CSS and a console (`src/widgets/scripted/`, the example in `widgets/example` with its `infopanel.d.ts`). The server's package store (`/api/packages`) installs, lists, serves and loads unpacked folders, checking each with `ips-package` on every read. A prototype gate measured it against the built-in widgets at 8, 24 and 48 placements (`docs/plugin-packages.md`).
- **For contributors: the package format.** Groundwork for widget and theme plugins that users can build, share and publish through Themely. `docs/package-format.md` defines `widget.json` and `theme.json`, the archive rules, grants, publisher and Themely signatures and the signed catalog. The new `ips-package` crate is the one checker for all of it, with a command line (`check`, `pack`, `verify`, `diff`, `catalog`). `tools/packages/sign.mjs` is a JavaScript signer that the crate's tests hold to the same bytes. `docs/plugin-packages.md` records the design: built-in widgets stay in-process, other people's widget code runs in a QuickJS guest rather than an iframe, and Themely is the marketplace. `docs/themely-contract.md` mirrors Themely's API for it.
- **Theme palettes with their own cards.** A theme's palette can bring its own card, not only an accent, so one theme can offer four skies (Glass) or a light and a dark palette (Cozy, Comic Book, Minimal). A card can also set its own small-print and gauge-track colours, for vivid cards the usual grey can't be read on. Each palette is checked for contrast on its own card. A card's paint can use the theme's own images, and they may be animated SVGs (Holiday's twinkling lights and falling snow): they move at Full Effects and hold still below it, in lite mode and with reduced animations.
- **Guides for creating themes and widgets.** `docs/creating-a-theme.md` and `docs/creating-a-widget.md` are the path from an idea to a finished theme or widget: what to make, the files, the colour and layout rules, the checks, the theme audit and what its findings mean, publishing, and a checklist for each.
- **For contributors: the theme audit.** `tools/qa/theme-audit.mjs` draws every widget at every size and view under every Look, every installed theme and each of its variants, and every page palette, and lists each widget whose colours aren't the theme's, whose text doesn't read on its ground, or whose content runs out of its card.

- **Rust Panel as a data source.** Studio reads sensors from Rust Panel as well as InfoPanel: both serve the same Data API, so layouts, sensor names and `.infopanel` exports work unchanged with either. Data › Connection has presets for **InfoPanel (3921)** and **Rust Panel (39210)** or **Custom**, separate host and port fields, and **Answered by**, which names the app that answered (`GET /api`) and its version; the status card's Data API section has the presets too. The setup's **Data checks** find the app that answers (the address set, then each app's default) or let you pick it, and for Rust Panel check its `config.toml` (`[api]` `enabled`, `address`, `port`) and that rust-panel.exe runs instead of InfoPanel's settings.xml and version. **Installed in InfoPanel** in the import is turned off, with the reason, when the data source is Rust Panel. `tools/mock-data-api.mjs` serves a stand-in Data API (Rust Panel or InfoPanel) for trying it.

### Fixed

- **The Marketplace follows Themely's key list, so Themely can replace its signing key without an app update.** The app used to have Themely's signing key built in, so a new key would have stopped the catalog, the revoke list and every package review from verifying until an update shipped. It now has only Themely's root key built in. The root signs one thing, the list of Themely's current signing keys, which the app fetches at start and every six hours, checks, and keeps on disk so it still works offline. A key the list marks as revoked is never trusted.
- **One Rust Panel plugin in Themely's catalog no longer empties the Marketplace.** Themely lists Rust Panel plugins beside widgets and themes. The app refused the whole catalog when it met one; it now skips listings of a kind it doesn't install and shows the rest.
- **Touch panels: the kiosk needs Interactive on.** The guided setup and the Touch page said to turn Interactive off, which puts the web view under a full-page click-blocking layer (Rust Panel draws one) and makes every touch land there instead of on a widget: the panel said **Ready**, calibration worked, and touching the screen did nothing. Both now say to turn Interactive on; the touchscreen is on WinUSB, so Windows still never sees the touches.
- **FPS graphs no longer spike on Rust Panel's RTSS.** The frame-time graph and Frame pacing drew Rust Panel's last ~300 raw frames, one point per frame, so a second of each frame's jitter filled the whole line. They now draw the once-a-second reading by default, the same smooth line InfoPanel's RTSS gives; **Graph detail** in the widget's options keeps **Every frame** for seeing each frame's jitter. The Frame histogram still counts every frame.
- **Themes apply everywhere.** Every card wears the screen's Look as one unit (its colour, ink, accent, status and series colours together), a theme pack also sets the screen's own colours, and every widget and widget package reads the same set of colours from its card, so a light theme gives every widget a light card with dark text (#454).
- **Text reads on every theme.** Text, secondary text, small print and status colours are now kept readable on the card and on the panels and chips the card draws: the OSD strip's reds on macOS, Glass and Nature, small print on iOS and Instrument, status badges on cream cards. Widgets that drew their own amber and red (batteries, status tracker, Bluetooth, OBS and audio buttons, the volume mixer) use the theme's, an asleep device dims without fading its text, a heat map's numbers are black or white for each cell, chat names and Steam states stay readable, the mixers' LCD follows a light card, and text over game art reads under a light theme (#456).
- **Widgets fit under every theme.** Big numbers, Departures' rows, the FPS trend panel, Coding Agents' session cards and its summary measure what fits instead of guessing, so a theme with a wider or monospaced font no longer cuts them off (#456).
- A theme pack's CSS for the card itself (its `::before` and `::after` decorations, such as Field Kit's ink tab and corner and Tape '86's stripe band) now draws; it was written but never reached the card.
- **Widget packages: first commands, zoom and the step budget.** A widget package's first commands to its connector were sometimes lost, so it showed nothing until it asked again; every command now goes, in order, and always gets an answer or an error. A widget can read how much the app zooms it (`ctx.zoom`) and its size on the screen (`ctx.screenW`, `ctx.screenH`). One slow step, such as the first on a worker that has just started, no longer stops a widget: it stops when it is slow step after step, or on average, and a runaway still stops at once. A chart line drawn as one long SVG path is no longer cut. `docs/package-format.md` now gives these rules and the markup limits.

## [1.4.0-beta.3] - 2026-11-30

### Added

- **Theme strip and favourites.** The Theme page shows a row of theme cards under the preview in place of Try another: your favourites first, then the applied theme, the packs, plain and saved themes. A click previews a theme, the arrow keys step through them, and Enter applies it (with Undo). Star a theme to make it a favourite: favourites have their own filter and group in Browse and their own entries in Ctrl K, and they are kept with the studio's preferences, so the desktop app and a browser studio share them.
- **Theme packs can cut, fade and decorate.** A pack's CSS may now cut corners and chamfer cards (`clip-path`), fade edges with gradient masks, round corners, and add `::before`/`::after` decoration (labels up to 64 characters, scanlines, brackets) that sits inside the card and never takes a click. Packs you import can also use gradients, `color-mix()`, their own `@keyframes` and images from their own folder. Widgets still can't be moved, resized or hidden: the import check now also refuses a clip, mask or decoration that hides or covers a widget's text.
- **More pack CSS.** Packs can use the `border-image` shorthand, give cards and parts a border style and colour (never a width), and mask real elements with their own images: the import check reads the image and refuses one that fades text below half, or that it cannot load. Imported packs can also define px or % lengths (`--pack-cut: 12px`) and use them wherever a length is allowed, held to the same limits.
- **Pack frames, ornaments and FX levels.** A pack can now ask for a card frame (`cut`, `bracket` or `notch` corners up to 20 px, with a thin stroke in its accent) and up to four ornaments (`micro-print`, `ticks`, `reticle`, `label`, text up to 64 characters), drawn by the app inside the card's padding; the old `edge` and `ornament` fields still work. Four animated effects join the list (`glitch`, `flicker`, `rgb-split`, `interference`), each at most 3 flashes a second, and a pack may run two animated effects at once. Each screen has an Effects setting, Full, Calm or Off; with no choice it is Off under reduced motion, and Calm is the most a screen in lite mode draws. Look colours may be written in `oklch()`, checked for contrast as the colour actually drawn.
- **Bigger packs, softer budgets.** An imported theme pack may now be up to 1,024,000 bytes (it was 512,000), with files still at most 256,000 bytes. For contributors: a built-in pack that grows past its budget now prints a warning instead of failing CI, and fails only at that same 1,024,000-byte ceiling; `npm run perf:all` also warns when the heavy kiosk screen idles above 100 ms of work a second or 24 MB of memory.
- **Four new widgets.** **Ping** shows the round-trip time to a host you type; the dashboard server probes only hosts saved in your widgets (at most 8, every 2 to 60 s, 2 s timeout), and `PING=off` turns it off. **Hourly Weather** shows the next hours for one place: condition, temperature and chance of rain each hour, from Open-Meteo. **Mixer Solo** mutes every other channel with one tap and, on the second tap, unmutes only what it muted, also after a reload. **Stream Stats** shows OBS's bitrate with its trend, frame rate and time on air, and the viewers on Twitch and YouTube.
- **Look knobs where you edit.** Panel items and several selected zones get the Look knob row, a Look with variants shows a Variant knob, and changing one knob in the inspector detaches only that knob, not the whole section.
- **Apply to other screens sits beside Save look** in the theme editor, one click closer.
- **Long page lists in the live popover** switch to a drop-down past seven pages.
- **Cyberspec theme pack.** A cyberpunk look after the Cyberspec kit by Agnel Nieves (MIT), in the kit's own display face, Kode Mono (OFL), for its titles, with Rajdhani and JetBrains Mono. Its cards are the kit's panel: two cut corners, a band down the leading edge, a faint dot grid and tint, a header rule, an outer glow, a tab that sticks out and a caption of micro-print above the card, the lines turning yellow or crimson while the card shows a warning or a critical reading, on a framed screen with a notched tab, corner reticles and a dot grid. Headers, chips, tabs and the current row of a list turn into solid tone slabs when they matter; hero values are big readouts with small decimals over a share rule; bars are 20-cell meters with peak hold and threshold marks; rings and friends' avatars are hexagons; graphs have the kit's dashed grid, end square and striped bars; and lists are ruled. Nine widgets take the kit's layouts (below). Titles clip in, decode and glitch once as a card arrives, numbers glitch now and then, list rows slide in and the page boots card by card. Its effect script scans each card in with a bright edge while brackets trace round it, streams a circuit trace along the foot of every other card, throws a burst of data points off a card whose state turns warn or crit and breathes an outline round it, marks a value that moves with a chevron, and passes a slow scan bar down the page. Rolling numbers, the animated radar and circuit page art, flicker, a tracking sweep and a screen tear are offered as switches in the Motion group, off by default, to keep the pack's default effects inside the 20-card page's budget. The six variants are the kit's themes (Crimson, the pack's own, then Voltage, Toxin, Ice, Ultraviolet and Monochrome), each deriving its text and secondary text from its accent, and charts, meters and weather icons follow the variant. All of its motion stops at Off, in lite mode and with reduced motion, and its faint CRT raster at Calm.
- **Theme packs: variants with their own inks.** A variant can set text, secondary text, status, line and glow colours, not only the accent, or derive them from its accent in OKLCH (`{"from": "accent", "l": 0.94, "c": 0.03}`), so one rule serves every accent. The app works each colour out before drawing it, and a variant that sets one is checked for 4.5:1 text contrast.
- **Theme packs: tracking, case and figures.** Pack CSS may set `letter-spacing` (up to 0.15em), `text-transform` (`none` or `uppercase`) and `font-variant-numeric`; none can be animated, and font sizes stay the app's.
- **Theme packs: richer frames.** A frame can give each corner its own kind (`byCorner`), draw an accent `spine` along one edge (1 to 6 px), a `tab` at a corner (up to 64 by 8 px) or a `double` line, and set its line strength (`alpha`, 0.2 to 1). Each is drawn only where the card's padding holds it, and corner ornaments keep clear of a spine.
- **Theme packs: motion.** A pack's `pack.json` can declare text and card effects: titles that decode or glitch, numbers that scramble when their reading changes, cards that fade, clip or draw in as they arrive, an occasional flicker or scan line. The real text stays on the page (the noise is a copy screen readers skip), nothing changes size, and nothing flashes more than three times a second. A pack with motion gets a **Motion** group in the Theme view: **Level** (the screen's Effects), **Intensity**, **Speed** and a switch per effect, stored like the other quick changes. Retro touches from the same block: a boot that powers on like a tube (`crt`), a phosphor ghost of a number's old reading, a VHS tracking sweep and a rare screen tear across one card. A glitch also tears the page rail's logo with the titles (an image logo is sliced, shifted and split in the accent). Numbers can also roll their changed digits or count to a new reading and mark the change with a flash, an underline or a glitch, list rows slide in, glide to a new place when the order changes and light once when their words change, and a page can boot card by card with a line drawn across each (`value`, `list` and `boot`). At Calm only what plays as a card or a reading arrives is kept.
- **Theme packs: colour for labels and data.** A Look's `label-color` now colours the labels, and `series-1` to `series-6`, `meter-ok` and `icon-color` reach the widgets: System Overview, Network Traffic, Steam Friends and Coding Agents draw their series in them, level meters their safe zone and weather icons their colour. A colour set on a widget or under Status & series colors still wins.
- **Theme packs: effect scripts.** A pack may carry one small script that draws an effect over the cards (particles, a scan line, a pulse that follows a reading). It runs in a sandbox of its own (a QuickJS runtime in a worker), draws only shapes in the theme's colours on a layer that takes no clicks, never sees text or exact readings, and cannot reach the network, files or settings. It runs at Full (30 frames a second) and Calm (15), never at Off, in lite mode, with reduced motion or on a hidden screen; a script that is too slow gives way to the pack's other effects. **Pack effect scripts** in Browse themes, or `PACK_SCRIPTS=off` on the server, turns every script off. Scripts can also draw gradients with alpha stops, dashed lines with caps, joins and a moving phase, a capped glow, the lighter and screen blends, a clip to a card, a highlight, underline or wipe of a text box (its box only), and 500-point particle batches, and they hear when a card arrives, its value moves up or down or its state changes. A frame has a cost cap of 3,000, and the pack checker's perf run reports each frame's cost and any command it refused.
- **Theme packs: signatures and trust.** Imported packs show **Verified by Themely**, **Signed by ‹publisher›, not reviewed**, **Unverified**, **Changed since it was signed** or **Withdrawn**, and a changed or withdrawn pack is not used. A script runs for a verified pack, for one signed by a key whose new **Allow pack scripts** is on in Settings › Widget publishers, or after you allow it: the studio asks once per unverified pack, the kiosk never asks. An update must come from the same key with a higher version. Publishers sign with `node tools/packs/sign.mjs`, and `node tools/packs/themely-check.mjs` runs the checks a review runs: the validator, the script's analysis and a perf run, licences, and with `--render` shots at every size and Effects level.
- **Theme packs: component treatments.** A Look can ask for the kit's components, each off until it names it: solid tone slabs for headers, chips, tabs, rows and cards (always, on a warning or critical reading, or on a list's current row), with their ink checked to 4.5:1 on every tone and variant; big readouts with smaller decimals and a share underline, fitted to the card; 20-cell meters with peak hold and threshold marks, tick-ruler levels with a square thumb and gapped stacked bars; hexagon gauges and avatars; signal graphs with a dashed grid, an end square and striped bars; ruled list rows; and `card-style: anatomy`, the kit's card head (category and icon over a display title and a rule) and foot (chips with the widget's name and layout) on every card with the room. A frame can add a band, a tint, a dot grid, a state colour, a header rule, an outer glow, a caption above the card and a tab that sticks out, all without moving a card, and the page a dot grid and a framed screen with a notched tab and reticles. The default Custom gauge takes the Look's hexagon ring, and Wave Link's levels, lying or standing, its cells or ruler.
- **Theme packs: widget layouts.** A pack's `look.json` can name a layout per widget kind (`layouts`): the widget draws the same data another way, with its own code, at the same size. The layouts: Calendar's month navigator (the Sunday column hatched and struck through), Day Planner's departure board, Network Traffic's signal graph, Sensor's readout with low, mean and high, Steam Friends' crew roster with hexagon avatars, Weather's ticket slab, Notifications' tabbed feed, the Visualizer's spectrum receiver, System Overview's power draw, and tone-slab alerts and island. Widgets that offer layouts have a **Layout** row in the inspector (**Theme's choice**, or a layout that sticks whatever the theme), Theme lists the layouts a pack names, and the validator refuses an unknown widget kind or layout.
- **Theme packs: animated page art.** A page layer's SVG can move (a turning reticle, a tracing line, a pulsing lamp) within a checked subset of keyframes and SMIL. It moves only at Full and is drawn still at Calm and Off, in lite mode and with reduced motion. A pack can offer it as a **Page art** switch in the Motion group, off until the user turns it on (`motion.art`).
- **Building an advanced theme pack.** A new guide in `docs/` builds the Cyberspec pack step by step, from the kit's licence to signing and testing, with every snippet checked by the validator.
- **Widget QA for contributors.** The `?widget-qa` page wears any built-in Look, theme pack and variant as the kiosk does, shows every widget kind, the page rail and the other surfaces, and checks theme adoption and a theme switch round trip. **Copy for Claude** copies a frame report to paste into a chat, `window.__qa` drives the page from the console, and `npm run qa:report` prints the same report from the command line (JSON or `--md`, `--shots` of the frames with issues, `--fail-on issues`). Its top bar groups the controls into **Look**, **Overrides** and **Grid** popovers, a **Data** switch and a **⋯** menu, with a chip for each active change. A widget list on the left (search, Issues, Theme flags and Notes filters, a status dot per widget, `j`/`k`) and an inspector on the right show what a clicked frame found, with its settings and files; `focus=<id>` shows one widget at every size. Notes are written in the inspector, marked open or fixed and worked through as a queue (on the dev server they are saved to the repo's `notes.json`; a build copies them instead), and `npm run qa:report -- --notes` lists them.

### Changed

- **Settings: Connections, Coding agents and Touch.** Each connection (OBS, Twitch, YouTube, Stream Deck, Calendar, Peripherals) folds to one line with its status and opens when a link or search lands on it. Coding agents shares one note for the two answer switches and folds the answers log. Touch keeps panels, touchscreens and the everyday kiosk switches in view, and puts gesture tuning and virtual test panels under a closed **Advanced** (search for "gesture tuning" opens it). The browser Settings window names its second group "Studio and dashboard", as the desktop one does, and Help names Settings pages the way the app does (Settings › Server, Settings › Touch).
- **Widget builder and gauge editor.** Both bars keep **Export** in their **⋯** menu (the builder's also has **Discard changes**), and the gauge editor drops its second "Gauges" link beside the back arrow. In the builder, **Snippets** start folded and the Block tab shows the basics first, with **Style**, **Layout**, **Shows when**, **Details** and **Sizes** in folds that stay as you leave them. In the gauge editor, **Value range** and **Colour zones** appear once, in a **Range and zones** fold, instead of under every part, and Shape, Ticks and Value text keep their less used rows under **Advanced**. Help for gauges and the layer menu is up to date.
- **Screen settings and the Settings window.** In Screen settings, rotation lives in **Pages**, the grid folds inside **Size and fit**, and **Performance** shows Frame-rate cap and Animations, with the other rows and **Switch with the app in front** under a closed **Advanced** (a link to a hidden row opens its group). The display name is set in the **Copy kiosk link** popover. Ctrl K has **Screen settings…**, **› Performance** and **› Advanced**. In Settings, **Actions**, **Touch** and **Widget publishers** sit in a closed **Advanced** group, General is grouped as Startup, Window, Appearance and a folded **Memory** (Design preview data lives in Studio › Canvas), Server shows the kiosk URL first with auto-restart under **Crash recovery**, and the sidebar's Releases link is gone (Changelog has it).
- **Alerts & Island.** The Alerts bar has one **⋯** menu (Alerts on, Mute for 1 h, Alert defaults…) beside **New rule**, with a "Muted until …" or "Alerts off" chip while either applies; both are also in Ctrl K. Rules have a row **⋯** (Duplicate, Delete), and the presets live under **New rule**. In a rule, **Timing**, **Also do** and **Override defaults** start folded, each with a one-line summary, and the longer notes are info tips. The Island tab is grouped as Layout, When idle, Notices, Look (was Theme) and Alerts, with the less used rows under a closed **Advanced**.
- **Data sources.** The bar has **Filters** (health, type, Hide empty and Only in use, with a count of the filters that are on) and one **⋯** menu for the Data API: copy the push URL, copy or save the troubleshooting report, Endpoints, the Data API index and Clear pushed values. The **Add source** button is gone: it added no source, and its three actions are in that menu. Ctrl K **Data** is now **Data sources**.
- **Widgets and Gauges.** Gauges is a tab of Widgets instead of its own item in the sidebar (Ctrl K Gauges and every link still land there, and Widgets opens on the tab you used last). The header has the Widgets / Gauges tabs with their counts, a ⋯ with Import a widget package and Import a gauge, and New widget or New gauge. On the Gauges tab, the copies kept before an update are under Older versions on their gauge (Duplicate brings one back), the presets are one row with All, the gauges placed on your screens are one line that opens the table, and a gauge's detail has Edit, Add to canvas and a ⋯ with Duplicate, Export, Rename and Delete.
- **Library.** The list on the left has three groups, Smart, Yours and Built-in, that fold and stay folded; Library opens on All yours (everything you added or saved) and then where you last were, and a new Screen backups entry holds the copies saved before an update. The bar above the items has Filter (tags, used by any screen), Canvas files, Clean up (not used, large files, duplicates, older versions with Update all, remove the unused files), sort and Select for picking several. Cards show type and size; the detail panel shows only for a selected item, with its main action and a ⋯ for the rest. The Media entry is gone: All yours, Images and Videos cover it.
- **Theme page.** Customise is the page and Browse themes a view you open from the header and leave with Back to Customise; Browse's filters are one row (All, Favourites, Packs, Plain, Yours) with a Style dropdown. The header's ⋯ holds Import a pack, Save as new theme, Update, Reset, Rename, Duplicate, Apply to other screens, Lock all and Delete. The current theme is one card with its number of changes, Change and Reset; Basics (accent, cards, corners, density, font, background) are always shown, and Advanced is one row per group with its count, locks on hover and the same blue dots as the inspector. The preview's zoom sits in its corner, and widgets that set their own look are one line with Make it follow.
- **Screens.** New screen is the one main button; Import, Import .infopanel and Export & back up sit in the header's ⋯. Each display is one row with its preview, a Live badge, a line such as "Touch ready · connected 9 h · cycling paused", what it shows and a ⋯ with its actions; Add display opens the kiosk link with Copy. The show filter is a dropdown beside sort, grid cards show size and pages (the list keeps widgets and the page strip), and a screen's menu is grouped, with the rarer items under More. The saved copies in your Library are one Backups row that opens them in Library.
- **Editor panels.** Layers is the left panel, and Add widget at its top opens the picker over it (search, the four kinds, presets, drag to the canvas). A Pinned group at the top of Layers lists what is pinned, hides the pinned layer on the page and pins a widget; a row opens the pinned layer with that item selected. A widget's inspector shows its size and place in the header with a ⋯ menu, presets in one dropdown, search as an icon, Advanced under Style, a blue dot on each setting that differs from the theme (hover it to reset), and its cells under Size & position. The page inspector sums up the page's own theme in one card with Edit in Theme and Reset page, and keeps Duplicate and Delete page in its ⋯. A pinned widget's inspector has Pin and Widget tabs and Move all for the widgets it covers. Tips show one at a time.
- **Editor canvas.** The page tabs sit in a bar of their own above the canvas, with a new page button, All pages and the Page / Pinned switch; the page the kiosks show has a screen icon, a page with a warning an amber dot, and a long row of tabs scrolls. All pages replaces the strip under the pinned layer: every page as a thumbnail to reorder, rename, give an icon, duplicate or delete, the pinned-layer thumbnails switch and the kiosks' rotation with Pause and Resume. The bar under the canvas gains a snap switch and one Live data / Frozen button with its menu, and a click on the zoom fits the screen; Add widget stays in the left panel and Ctrl K. The status bar is gone on desktop (a phone keeps it): its hints became tooltips and a tip the first time you edit. Ctrl K can now rename the screen, move a page, set its icon, pause the rotation, zoom to the selection and more.
- **Status card.** One card at the bottom of the sidebar shows how many displays are live and the Data API's state, and opens one panel with the kiosk controls (page, rotation, dim, Dynamic Island, reload, kiosk view) and the Data API details; it replaces the Live button and the Data API card. Edit opens with the sidebar collapsed until you choose otherwise.
- **Theme packs reach alerts.** Alerts, the dynamic island and toasts are set in the worn pack's font (a font chosen for the island still wins), and a warning banner takes the Look's warn colour where its text stays readable, amber otherwise.
- **One look across the studio.** Buttons, icon buttons, toggles, segmented controls, menus, right-click menus, popovers, tooltips, tabs, toasts and sliders are now one shared set, each with clear hover, focus, disabled and selected states. Primary actions are off-white everywhere (two were blue); blue marks only selection, focus and links. Labels use sentence case.
- **Tips where you need them.** The Quick tips card is gone: each tip now shows beside the thing it explains, and closes for good once dismissed. The editor's left panel starts collapsed the first time you open a screen and then remembers how you left it.
- **Add panel view options.** The Add panel has its own **View options** (list density, preview on hover); the same settings stay in Settings › Studio.
- **Charts describe themselves.** Sensor history charts in Data sources, Alerts and sensor rows draw one way and carry a screen-reader summary of their range, latest value and trend.
- **One corner control.** The theme editor's Corners knob and the look card's Base corners are now one control; existing screens keep the corners they have.
- **A widget with its own Look follows that Look's card** instead of storing a copy of it.
- **The studio canvas hides the ornaments the kiosk hides** at the screen's size, not at the editor window's.
- **A pack's own CSS animations follow the Effects level.** They run at Full only and stop at Calm and Off, in lite mode and with reduced motion, so a pulsing lamp needs no switch of its own; a pack cannot override it.

### Removed

- **Widgets no longer set `--accent` or `--wp-fg`/`--wp-muted`.** Custom CSS inside a widget should read `--w-accent`, `--w-fg` and `--w-muted`; `--accent` is the theme's own token again. `--wp-accent` and `--wp-radius` keep working.

### Fixed

- **The theme message no longer covers the last row.** On the Theme page, the message after a theme change sits in the bottom-right corner of the preview column, and Browse and Customise leave room under their last row, so **Saved and template themes** can be reached while the message shows.
- **Declutter follow-ups.** A screen backup duplicated in Library is a profile of its own (named "(restored)"), not one more backup. Ctrl K opens the palette while a dialog is still closing. The Theme page's "Theme changed to …" message floats at the foot of the preview instead of pushing the preview and panel down. Widget styles sit under Yours in Library. Library's upload tile and Sort menu are proper targets for assistive tech (the accessibility check now runs on each view once it has loaded).
- **Cyberspec keeps System Overview's layout.** Cyberspec no longer swaps System Overview for its power draw layout, so the widget keeps its CPU, GPU, RAM and VRAM rings under the pack; the power draw is still there to pick in the widget's Layout setting.
- **Theme colours on the rail and alerts.** A Look variant's text colours now follow the accent you pick (the Accent knob, a palette, a widget's own knob), and screens saved with the old ones are put right when the studio opens them, so the page rail's icons no longer keep an earlier variant's tint, and a widget's own accent pick keeps them in step for the next theme switch. Under a theme pack, alerts and the island take the screen's accent and status colours (an Ice info slab is no longer crimson), and toasts of every severity take its tones where their text stays readable.
- **Switching themes.** Switching from a Look with a variant (or Term's page background, or a template theme's widget colours) to another and back no longer leaves the old colours behind on the screen and the kiosk. Screens already saved that way get the variant's colours recorded as the theme's when the studio opens them, so the next switch clears them; nothing you set yourself changes.
- **Theme packs: chip colours.** A layout's outline tone chip now takes a pack's chip ink, so Field Kit and Tape 86 chips are readable on their dark chip bars; the import check no longer reads Cyberspec's slab text, hex rings and the Widget QA page's own header as problems.
- **Theme packs.** A user pack built like Cyberspec is no longer refused at import: the render check counted text a box already hid (a widget running past its card's frame, a rolling number's next digits) as cut by the pack's clip-path, and read the same mask a pixel off as fading text. Steam Friends marks only the first friend in a game as the list's current one, not every friend playing. System Overview's power draw shows only the rows that fit whole, so its last row is never drawn under the temperatures, and a narrow month navigator's footer shows the event's time instead of its title cut short. A widget whose frame draws outside the card measures its content correctly. A widget in a page rail slot is the rail's chrome and no longer wears the pack's card frame, band, tab or caption. A pack's effect script no longer makes the page draw a frame of its own for each of its frames, which took about 20 ms of main-thread work a second on a 20-card page. A pack's corner ornaments no longer overlap the content of 1x1 cards: they draw only where the padding is wider than their band. A pack's page effects (glitch bars, flicker, rgb-split, interference) and a layer's glow are drawn in the screen's accent, so they follow the variant, instead of a fixed cyan or the accent of the studio around the screen. In the Theme view, a pack with many variants gets a dropdown instead of a row that cut off its first choices, the Cards row no longer covers its own name, and the Motion switches are one list under their row.
- **Keyboard.** The Data sources point list is one Tab stop (arrows, Home and End move inside it) instead of one stop per point; colour swatches show a focus ring; a key pressed the moment Library, Gauges or Widgets opens no longer reaches the screen behind it.

## [1.4.0-beta.2] - 2026-11-19

### Added

- **Device Batteries: your wireless devices' charge, right on the dashboard.** The new **Device Batteries** widget (Hardware) lists every device the server polls — mice, keyboards, headsets, controllers and phones — with its charge, whether it is charging, asleep or low: one row per device with a charge bar, a ring per device (Tiles), a chip per device with a battery glyph (Pills), one chosen device (Single device), or the devices ranked lowest first. **Charge as** draws the bar, the percent or both. Asleep devices keep their last charge, drawn faded, the way a receiver keeps a sleeping mouse; a device at or below the low threshold (default 15 %) is drawn in the theme's critical colour, never a fixed red. Three presets fill the page rail: the lowest charge as one ring, one device with its icon over a battery glyph, or up to three devices, each with its icon, charge and a charge bar; with **Charge as** set to Bar, that slot fits every device as its icon and a battery glyph.
- **Connections › Peripherals: the devices connection.** Turn the master switch on and the server starts polling every 60 s (30 s to 5 min, your choice); every device it finds is listed with its kind, how it is connected (2.4 GHz receiver, Bluetooth, USB cable…), its charge and its state, so you can rename it (your name wins everywhere), hide it from the readings, and set the low threshold. A change saves and takes effect at once — the switch, interval and threshold are read before every poll, no restart. `DEVICE_BATTERIES=off` forces the source off whatever the switch says.
- **Reads your devices the way batterymon does: no vendor software, no admin, no driver.** The poll core is the batterymon-proto drivers ported into the server (Logitech, Razer, SteelSeries, Corsair, HyperX, Glorious, Pulsar/ATK, Keychron, LAMZU, Endgame Gear, WLMouse, VAXEE, Finalmouse, Ninjutso, Rapoo, AULA/MCHOSE, Royal Kludge, ASUS ROG, MSI, Sony, Jabra, JBL, MOONDROP, Fractal, Flydigi, GameSir, 8BitDo, PlayStation, Steam Controller, Cooler Master, ZOWIE, DAREU, Areson, Fantech, Machenike, HECATE, Redragon, Attack Shark and the other shared-protocol families), plus the generic fallbacks: any Bluetooth device Windows knows a battery for, the standard HID Battery Strength reading, Xbox and other controllers through Windows.Gaming.Input with the XInput fallback, AirPods and Beats from their BLE advertisements, Samsung Galaxy Buds over Bluetooth, any Android phone linked with Phone Link, and every headset the (optional) HeadsetControl supports. Vendor software (G HUB, Synapse, iCUE, GG, NGenuity) can stay closed; only documented read-only battery queries are ever sent. The details and limits are in Help › Connections › Peripherals and the [security model](security.md#device-batteries).

### Fixed

- **Dropdowns near the window's edge open the right way.** A dropdown next to the right edge of the window opened in the narrow space beside it, one letter per line; it now opens leftward and keeps every option on one line.

## [1.4.0-beta.1] - 2026-11-17

### Added

- **Move and size blocks right on the widget builder's preview.** Drag a block to reorder it or put it in another container; Esc cancels and a refused drop says why. Handles between blocks in a Row or Card set their share, snapping to 1:3, 1:2, 1:1, 2:1 and 3:1, and in a column the left and right edges set a block's width, in a row the top and bottom its height. Ctrl and Shift select several blocks; the arrow keys walk between blocks and Alt+arrows move one. Right-click a block for the layer menu: **Wrap in a card or grid**, **Unwrap** (`Ctrl+Shift+G`), **Copy style** and **Paste style**, **Move to** and **Select**.
- **Place blocks freely in the widget builder.** **Place freely** on a card, a Row or a Grid lets you drag its blocks anywhere, side by side or over each other, and size them from eight handles (**Shift** keeps the shape, **Alt** resizes from the centre). Magenta guides snap to the other blocks and to the container's edges, centre and padding, with distance marks for equal gaps; hold **Alt** to place without snapping. Drag on empty space to select several, align and distribute them from the **Arrange** bar, nudge with the arrow keys (1 %, or 10 % with **Shift**), and lock a block with `Ctrl+Shift+L`. In a free card, dragging a block inside a group places that group freely in the same step.
- **Grid areas, backgrounds and more in the widget builder.** A Grid's columns and rows take their own sizes and each block covers the cells you pick, dragged and resized on the preview. Any block can be its container's background, with fit, position, opacity, blur and inset, and a warning when text sits on a strong one. **Largest: Any** lets a widget take any size up to 12×12, and **Check every size** lists the sizes where it crowds or its text gets too small. Layers has a search. A block can show only when a reading is above, below or equal to a value, several selected blocks are edited together, **Save selection as a snippet** keeps your own snippets, and blocks can fade in or pulse while critical (both off with reduced motion). These recipes are saved as format 2.
- **Preview a theme before you apply it.** In the Theme view, click a theme or a Look to see it on the canvas without saving anything. **Previous** and **Next** (the arrow keys) step through them, **Apply** (Enter) applies it in one undo step to all screens, this screen or this page, and **Cancel** (Esc) or leaving the view drops it. Options: preview on hover, keep your background, **Compare** the current and previewed theme side by side, and **Show on the kiosks too**, which shows the preview on your displays for up to a minute.
- **One Displays list and guided touch setup.** Screens lists every display once, online or offline, with the screen and page it shows and its touch status. A screen's menu has **Show on** and **Use on touch panel**, so a touch panel's screen is chosen in the studio and its address is never edited. **Set up touch** walks through turning it on, the driver, pairing, size and rotation, the InfoPanel address and a test tap, and can be resumed. **Settings › Touch** is rewritten around the same steps.
- **Pin any widget.** Right-click a widget on the canvas or in Layers and choose **Pin to edge** to move it into the pinned layer with its settings. The rail's profile chip can be edited like any rail item: icon, image or colour mark, shape, tint, label, touch and shown or hidden.
- **A page rail for the kiosk.** The new **Page Rail** widget, pinned to an edge, lists your pages with their icons and marks the page shown in the Look's accent. A tap shows a page; the rail can also hold actions (a page, the page lock, a mute, an OBS button's request) and small widgets, each with its own tap, hold and double tap. A dot tells you an agent is waiting or an alert is showing on that page, and **LIVE** that OBS streams. It has the profile chip, the page lock (**Auto** or **Locked**) and a clock at its foot, and smaller buttons on short screens, never under 48 px.
- **Pin a widget in place.** Right-click a widget, or several selected, and choose **Pin here**: each keeps its cells on every page, so three widgets pinned side by side make a strip that stays put while the pages change. Those cells are taken on every page: a widget you add, move or resize goes around them. A widget already on them on another page is never hidden: it is drawn under the pinned one and listed in the pinned widget's inspector with **Move**, which puts it in the next free spot, and its page's thumbnail carries a mark. **Pin to edge** comes after it in the same menu. With **Pinned** on, drag a widget pinned in place to move it and its corner to resize it; **Move to page** puts it back on the page. One undo step each.
- **Pin widgets in Edit.** **Page** and **Pinned** in the top bar switch between the page and the screen's pinned layer, drawn on the canvas as the kiosk draws it. Pin a page rail, a now-playing bar, an agents panel or a status bar, and set its pages, edge, size, **Make room** or **Float on top**, and its gap to the edge; hide the layer on one page, or copy it to every profile of the same size. **Edit rail items** sets a rail's pages, actions and widgets with their icons, shape, tint, label, tap, hold, double tap and badge, and warns when they don't fit its height. A widget on the same edge as the Island gets a warning. The page tabs' thumbnails and the pages under the canvas show the pinned layer. Every change is one undo step.
- **Profiles that follow the app in front.** A screen can list programs (**Screens › Switch with the app in front**); while one of them is in front on this PC, its display switches to that screen, among the screens of its size, and back when another program comes to the front. Tap or hold the rail's profile chip to open **Profiles**: pick a screen, see **Matches now**, turn switching off, or **Lock to** the screen shown so nothing in front moves it. The server reads the program in front on Windows only while a screen lists programs, and keeps only its file name. Off until you list a program.
- **Your own images and a logo on the rail.** A rail item's icon can be a PNG, WebP, GIF or SVG you upload, or a program's own icon: type its file name, such as Chat.exe, and InfoPanel Studio reads the icon on this PC. A logo at the top of the rail sits on a plate picked from the image (none, the card colour, or the text colour, so a light logo stays visible on a light Look), which you can change. A screen reader hears an image as the item's name and what a tap does, such as "Hexmark logo, opens profiles". **Export this screen** now carries the images the screen uses, and importing the file brings them back. User packs can bring GIF images.
- **Pages follow your finger.** With page dots and swipe on, a page that fills the screen moves as you drag it and the next page comes in beside it, under the pinned widgets; let go past a quarter of the way to move on. With reduced motion a swipe changes the page at once, as before.
- **Tap, hold and double tap on any widget.** **Behaviour › Touch** in the inspector sets what a tap, a hold and a double tap on a widget run on the kiosk: a page, the next or previous page, the page lock, profiles, play/pause, next or previous track, a mute of one of this PC's audio devices, an OBS scene or the OBS mic. It works on a page, on a pinned widget and in a rail's widget slot; a press on the widget's own buttons and sliders stays theirs, and a drag still swipes the page. Media keys are pressed through a new guarded request, refused from another computer unless remote editing is on.
- **Your own widgets in the rail.** In the recipe builder's **Presets** tab, **Use in the page rail** turns a preset into a rail preset, and the stage shows it in a rail slot; the rail editor lists your recipes' rail presets and code widgets that offer themselves for the rail. A recipe with a rail preset is saved as format 2.
- **A rail preset for the Clock**: the time over the short date. The page icons gain a key grid, a keyboard and a muted microphone.
- **The Keys widget.** A grid of keys, like a Stream Deck on the panel: each key has a name, an icon (from the icon set, an image or text) and a colour, and its own tap, hold and double tap. One dot in a key's corner means a hold does more, two a double tap. A folder key opens more keys, and **Back** returns. A widget too small for its keys shows the ones that fit and a **More** key. Set them in the inspector's **Key list**. Enter or Space on a key works as a finger does: hold it for a hold, press twice for a double tap.
- **Run a command from the panel, off until you turn it on.** A key or a touch action can start a program on this PC once **Run commands from the panel** is on in the new **Settings › Actions**, and only commands you approve there, word for word, on this PC. A screen you import lists its commands for review and stays off until you approve them. Runs come from this PC's kiosk unless editing from other devices is on, start with no shell, and are all logged. **Hold to confirm** shows the whole command on the kiosk and runs it after a short hold, and **Test mode** checks and logs runs without starting anything.
- **Answer an agent's permission request from the panel, off until you turn it on.** Turn on **Answer Claude Code from the panel** or **Answer Codex from the panel** in Settings › Coding agents, and when the agent asks to run something, InfoPanel Studio opens a prompt over the panel on this PC with everything the agent wants to do, never shortened, and **Deny** and **Hold to allow**. The panel waits 25 s, then the agent asks in its terminal as usual; nothing is answered for you. Only that prompt can answer: no page, widget, other program or other device can, and the agent's helper takes an answer only when it carries a signature made with a key only you can read. Every answer is listed in Settings. The prompt sits centred on the page area, beside a pinned rail.
- **A Sessions view for Coding Agents.** A card per session with what it is doing and since when; a session waiting for permission says to answer in the prompt or the terminal.
- **Go live or stop in OBS from the panel.** An optional touch action, off until **Go live and stop in OBS from the panel** is on in Settings › Actions, and always held to confirm. The Stream Deck plugin is unchanged.
- **A Widgets page and a recipe builder.** **Widgets** in the sidebar lists every built-in widget, the recipes you made (**Yours**) and the packages you imported, with details, presets and the screens each is on. A recipe is a widget built from the studio's own blocks (Ring, Gauge, Bar, Sparkline, Value, Label, Weather icon, Image, Heatmap, Row and Repeat); it holds no code and follows the Look. The builder has a Layers tree with a menu, copy and paste across recipes, multi-select, drag and keyboard moves, undo per change, a preview at any size with Live or Sample data, plain problem and crowding warnings, hide and lock, snippets and `Ctrl+S`. Import and Export use a `.widget.zip` package.
- **Widget presets.** Each widget lists its presets in Add, and the inspector's Preset row applies one, or shows Custom. **Save as preset** keeps your own; they are Library items in **Widget presets** and travel with the config's export and import.
- **Weather for any place.** The server can fetch weather for places you pick from Open-Meteo, with no key and no account; only the place names and coordinates go there, and the credit is always drawn. Recipes draw it with a Repeat over a place list. `WEATHER=off` turns it off.
- **Signed code widgets.** A developer can ship a widget as a package with code in it. It loads only when signed by a key you trust: the InfoPanel Studio key is built in, and you add others in **Settings › Widget publishers**. The Widgets page shows each widget's trust, and **Third-party code widgets** and **Turn this widget off** switch them off for every kiosk within 30 seconds. `USER_CODE_WIDGETS=off` refuses them all.
- **More in the recipe builder.** Align on Values, Labels and Rows; Text or Muted colours; **Show in** to read a value in another unit (Hz to GHz, B to TB, B/s to GB/s, W to kW, °C to °F); **Low is bad** warning and critical levels for battery or free space; Labels built from parts, such as "7° / 2°"; heatmap cells, option hints and groups, image alt text and a header row for title, sub-title and icon. Values and Labels take a **Weight** and **UPPER** case; an **Opacity** step softens a block, and text is never drawn under 4.5:1 on its card (a step too faint for the Look is raised, and the builder says so); a card inside takes a **Surface** (None, Track, Raised) and **Padding**, the widget's card a **Spacing**; a Gauge a **Sweep** of 180°, 240° or 270° and a Bar a **Height**. A **Repeat** runs over the drives, CPU cores, fans, network adapters or GPUs your readings have, as well as places, and a **Grid** block lays out cells of one size, a cell per item of a Repeat inside it (a ring per CPU core); Fans, Disk I/O and Core Heatmap gain **Duplicate as a recipe**. Recipes using them are saved as format 2.
- **A new app shell.** A sidebar replaces the rail: Screens, **Continue editing**, Theme, Library, Gauges, Alerts & Island and **Data sources**, then Settings, **Help and shortcuts** and a **Data API** card whose popover has the address, latency, points, the last drop and the sources. It collapses to a rail, remembered separately for the editor and the other pages. Update, Restart server and Offline sit above the card when they apply. The Studio header stays in the editor; the new Frame logo is the app icon.
- **The Look view and its gallery.** **Theme** on the rail is now **Look**. Its column opens on the Look you use with four knobs, **Accent**, **Surface**, **Corners** and **Density**, each marked **Custom** with a reset once you change it, and **Choose a Look**: Classic, the 13 skins and the 12 sample Looks as cards drawn by the real widgets, with tag filters (minimal, technical, retro, neon, gaming, glass, light) and a search. One click applies a Look; the screen stores which Look and only what you change on top. A widget's Style tab starts with the same knobs. The old fine-tune cards are under **Advanced · Fine-tune**.
- **A Mode knob for looks that support light.** Classic, Paper, Field Kit and Tape '86 show **Mode** (Dark, Light) in the knob row; a light look offers no Dark. Light cards also carry their own status colours: Paper, Field Kit and Tape '86 set the warning and critical text of their mockups.
- **Four more Looks that wear their own art: Neon Stripe, Overdrive, Swiss Mono and Holo.** Neon Stripe has four glowing stripes behind near-black cards with red bracket headers and tick rings. Overdrive has chamfered yellow cards, an angled label bar, cyan numerals with a colour fringe and a red grid. Swiss Mono has numbered headers, light numerals and one orange circle. Holo has corner brackets, 270-degree glowing rings and, on the new Holo cockpit screen, elbow connectors from the core gauge to the panels around it. Each brings its own subset fonts (SIL Open Font License; the licence text ships in `licences/pack-fonts-OFL.txt`) and asks no font host for anything.
- **Five more Looks with their own type: Night Glow, Paper, Classy Black, Liquid Glass and Black and Gold.** Night Glow is blurred navy glass with a cyan-to-violet-to-pink edge, a gradient hero number and segmented rings. Paper is white cards on warm paper with a faint hexagon pattern and a purple-to-blue hero number. Classy Black is solid black with thin light numerals. Liquid Glass is frosted rose-violet glass over soft tinted light (at most 8 cards blur on a page, and a card fills to 0.90 where blur is off). Black and Gold is warm black with a gold sheen on the edge and numerals. A worn Look's type replaces the Font option while it is worn, and no Look asks a font host for anything.
- **Twelve sample themes in the Theme view.** Field Kit, Tape '86, Neon Stripe, Overdrive, Swiss Mono, Term, Holo, Night Glow, Paper, Classy Black, Liquid Glass and Black and Gold: each sets a card, an accent, text colours, a font and a page colour, following the look-system mockups as far as cards and colours go (frames, headers, art and effects come later). Classic stays the default.

- **An imported pack can bring a style sheet.** A `pack.css` may now paint the documented widget parts with plain colours. Before the pack is stored the studio tries it on every widget, out of sight, and refuses it if any text, gauge or content is hidden, covered by another box, off the page or can't be read. Changing a file of such a pack afterwards, or copying a style sheet into the packs folder by hand, stops the pack from loading until you import it again. Packs without a style sheet work as before.

### Changed

- **Unpin puts a widget back on the page.** Unpin used to delete a pinned widget; it now returns it to the page, and **Delete** removes it. A page rail can only be deleted.
- **A neutral highlight in menus and lists.** Highlighted rows in Studio menus and lists use a grey fill in place of the blue bar and tint, and a closed dropdown shows its full value on hover when it doesn't fit.
- **Uploaded SVGs are cleaned.** An SVG the server stores loses scripts, embedded web content, event handlers and links to other files or sites, and one it can't read is refused. A clean SVG is stored as it came, so nothing already in use changes.
- **Screens are saved in format 21.** A widget can be pinned in place, keeping its cells on every page. Screens without one look exactly as before. The first save after the update keeps the old file as `config.backup-before-v21.json` beside `config.json`; a format 20 version can't save over a format 21 config, and refuses a screen file exported from this version, so to go back, restore that backup.
- **Screens are saved in format 20.** A screen can pin widgets to its edges, drawn the same on every page: a widget pinned with **Make room** takes its width (or height) off the page, which lays out in the space left; one that **floats** sits over the page. A page can hide them, and a widget can store what a tap, hold or double tap does. Screens without pinned widgets look exactly as before. The first save after the update keeps the old file as `config.backup-before-v20.json` beside `config.json`; a format 19 version can't save over a format 20 config, so to go back, restore that backup.
- **Screens are saved in format 19.** Forecast, Threshold Timeline and Vitals become views of Weather (**forecast**), Session Stats (**lanes**) and KPI Tiles (**cards**) in every screen, profile, template and imported file, with their settings and the follow, lock and island links carried over. Nothing looks different. The first save after the update keeps the old file as `config.backup-before-v19.json` beside `config.json`; a format 18 version can't save over a format 19 config, so to go back, restore that backup.
- **Recipe widgets are saved as recipe format 2 when they need it.** A recipe that uses label parts, or any of the new text, colour, unit, threshold, weight, case, opacity, surface, padding, spacing, sweep or height settings, is saved as format 2; older versions can't show it and draw "$.format: not 1". Other recipes stay format 1, byte for byte.
- **Text lines in a recipe's column sit together.** They no longer spread over the column's height, so lines that were spread in saved recipes now pack together. The **Share of its row** field brings the old spacing back.
- **A warning level above critical keeps working.** With High is bad, a recipe whose warning level is past its critical level loads and draws as before; the builder only warns about it, and Save stays enabled.
- **Recipe `libre.*` rates read as bytes per second.** Download, upload, read and write rates were labelled KB/s; a recipe now reads them as B/s.
- **Paper shows keyboard focus, and Tape '86's bars are striped.** A control inside a Paper card now draws a violet outline while it has keyboard focus. Tape '86's "ok" bars are filled in its four stripe colours; warning and critical bars keep theirs.
- **Looks can tune graph fills, strokes and motion.** A Look can set a graph's fill fade and line width, the time and curve of the peak-hold mark and the summary meters. Classic is unchanged.
- **A Look's own "ok" colour reaches bars and rings.** On a Look that brings its own ok colour, bars and rings in the ok state draw it instead of the accent. Classic and the sample themes keep the accent.
- **Light status colours on the theme card of a light page.** The level ladder on a theme-coloured card now uses the darker status colours when the page is light; dark pages are unchanged.
- **Imported Looks: text may be translucent or written as rgb().** A user pack whose text colour has an alpha is checked as it looks on the card, and a text colour written as rgb() or hsl() now colours the panels and page title as it does in hex, also on a `#rgb` card or an `rgb()` page colour.
- **InfoPanel cards no longer blur what is behind them on screen.** A card saved with a background blur loads as before and its export still bakes the blur; it is just not drawn in the editor or kiosk. Its Background blur switch shows only on a card that already has one, to switch it off.
- **Panels wear a pack Look.** A stack or grid panel on Paper, Neon Stripe or any other pack Look now draws with the pack's numbers, type and colours: its card is the pack's surface, its text the pack's text, and a colour of an item's own that would vanish on the card (white on Paper) gives way to it. The overlay panel's title badge takes the pack's colours too. Paper's labels are set in a monospace face. Neon Stripe's and Holo's page glow is now the Look's own accent instead of the page's text colour.
- **Your packs are easier to bring in and keep.** A picked pack folder with big unrelated files in it now imports, leaving them out, as a zip does. With user packs turned off on the server the import buttons are gone. A pack whose id a built-in Look has since taken says so, and removing it no longer touches what wears the built-in.
- **Overlay panels and the page title read on light Looks.** On Paper, Field Kit and Tape '86 an overlay panel's widgets sit on plates of the card's colour instead of a dark scrim, and the page title takes the Look's text colour where it holds on the Look's page.
- **Text and bars in the accent colour darken on light cards.** On the Matte light surface (and light looks) an accent that fails 4.5:1 on the card, like the default green at 1.75:1, is darkened for text, rings and bars; ok, warning and critical readings and the level meters follow the card's own status colours. StreamControl, StreamMixer and MenuBar no longer paint dark chips on a light card. Dark surfaces are unchanged.
- **New names for the look.** "Look" replaces "Theme" on the rail, in the view and the command palette, and "Skin" in the Style tab; the Default skin is **Classic**. **Switch theme** is **Saved and template looks**, **Save as theme** is **Save look**, the **Palette** picker is **Colors**, the card's **Corners** are **Base corners**, and a widget's Styles are **Widget looks** (**Start from a saved look**, **Save look**, **Make this the Look for…**, **Library › Widget looks**). The Skin picker is gone: the skins are in the gallery.
- **Screens are saved in format 18.** The skins are now looks: each screen, page and widget records which look it
  uses in place of its skin (Default is the Classic look), and a screen or page that applied one of the sample themes
  records that theme and no longer stores that theme's card. Nothing looks different, except a panel whose screen was
  saved with the old "default" skin spelling, which now shows its own panel look, as with Default, and a page that had
  only a sample theme's card set, which now takes that theme's colours and font as well. The first save after the
  update keeps the old file as `config.backup-before-v18.json` beside `config.json`; an older version can't save over a
  format 18 config, so to go back, restore that backup.
- **The widget accent colour is now `--w-accent`.** Custom CSS can read or set `--w-accent` inside a widget; `--accent` is still set to the same colour inside widgets for this release, and `--wp-accent`, `--wp-fg`, `--wp-muted` and `--wp-radius` keep working. Nothing looks different.
- **Lower CPU with an audio meter open.** Widgets that read every sensor no longer redraw on each of the audio meter's ten updates a second unless they show an audio value.
- **Now Playing draws its cover backdrop unblurred in lite mode** (Max FPS below 60, or reduced motion), where the 28 px filter blur was redrawn for nothing. Limit blur still does not cap it.
- **The Brutal skin's accent offset sits inside the card.** Brutal widgets fill their whole frame again: the hard accent offset is drawn as a bar along the right and bottom inside the white rule, where it was a shadow outside a card shrunk by 6 px.
- **Glass cards with a blur stay readable over a solid page background.** Where the blur is switched off (a solid colour page has nothing to blur), a blurred glass card (Vibrancy, or Glass with a Blur set) fills to 90 % instead of staying see-through, so its text keeps its contrast on a light page. The default Glass has no blur and is unchanged.
- **Limit blur now caps InfoPanel canvas cards too.** A card with a backdrop blur above 12 px draws at 12 px while Limit blur is on (the default); the export keeps the full radius.

### Fixed

- **Dragging a picture in the widget builder raised Drop to import.** Moving an Image block started the browser's own image drag, which took the pointer from the move and showed the import cover. The block now moves like any other, and a drag that starts inside Studio never shows the cover.
- **The Theme view didn't show pinned widgets.** Its canvas, Compare and thumbnails now draw the rail, the edge items and widgets pinned in place as the kiosk does.
- **Screens showed touch as off after setup.** The studio couldn't read the touch state; it now shows the panel's real status.
- **The rail's profile chip ignored its image and label.** An image, hidden text and an edited label now reach the panel, and its tap does what is set.
- **A tap right after a page change could be missed.** A widget with a touch action listened for taps only once its touch code had loaded, a moment after the page showed, so a quick tap or double tap went unanswered. It now listens from the start.
- **Four widget fixes.** The Audio Fader's master channel now follows the card's text colour, so it shows on a light card such as Paper. The Timer's preset chips and Pause and Stop buttons, and the Stream Chat send button, are 44 px, a finger-sized target. The Clock reads this computer's clock instead of the sensor snapshot's date, so a frozen preview or a stale feed no longer shows an old day.
- **A Value set to Accent draws in the accent colour.** It drew in the text colour. A Value with no colour is unchanged and is now labelled **Text**.
- **A kiosk reading a widget while it was saved could show "Widget not available".** A save moves the old package aside before the new one is in; reads in between found nothing. They now wait for the save and get the whole package.
- **Recipe builder fixes.** Removing a choice no longer leaves a preset that disables Save (it goes back to the default); a deleted Image's picture no longer stays in saves and exports; with five or more recipes open the switch scrolls sideways instead of wrapping; and on the Widgets page, Delete and `Ctrl+Z` no longer act on the screen hidden behind it.
- **Visualisers show the sound in reduced motion.** With Reduce motion on, the still frame of a visualiser could stay at its idle bars while audio played; it now repaints once the first reading is in.
- **Now Playing tinted by cover art keeps its fallback fill.** Over a solid page colour a tinted card whose Look blurs now fills to the blur fallback like every other card, instead of keeping its own see-through tint.
- **InfoPanel export: level ladders on light cards.** A level ladder (audio meters) exported its amber and red from the dark card on a light card; it now exports the card's own warning and critical colours.
- **Stream Control graphs start on the first reading.** The viewer and mic graphs no longer open with a flat zero from before OBS answered, so the same screen no longer draws two different graphs depending on how fast the stream arrived.
- **Heat maps and visualisers start from the card colour.** The coldest colour of an accent ramp (Core Heatmap, CPU Monitor, System Overview, Follow in the visualisers) was always near-black; it now starts from the card's own fill on every surface (light, theme, and the dark and tinted ones).
- **InfoPanel export: warn and crit ring colours on the Theme surface.** They exported as the default blue; they now keep their colour.
- **InfoPanel export: gradient and glass cards export their card.** A widget exported through its converter on Glass, Tinted, Holo, Carbon, Studio, Vibrancy, Material, Synth, Cyber or Nixie lost its card; it now exports as the material's flat colour (Outline and Flat stay see-through).
- **Theme thumbnails draw skin and accent-tinted surfaces.** The mini widgets on a theme card lost their background and edge glow on surfaces mixed from the accent (the Cyber, HUD, Neon and Media themes read as plain cards); they now draw them, in the skin's accent where the theme sets none.

## [1.3.1-beta.8] - 2026-11-03

### Added

- **Mixer views for Stream Mixer, Volume Mixer and Wave Link.** Besides Rows, each can show **Strips** (channel strips with a fader on a dB scale, a level meter and an LCD readout) or **LCD** (one LCD screen, a line per channel), vertical or horizontal, with options for the strip, fader, scale, meter and LCD. Wave Link's inputs show in every view. Saved mixers keep the Rows look.
- **Page maps on the Edit page tabs** on hover or focus, a live dot in the Data view, and InfoPanel's own groups as a second chip row in Add.

### Changed

- **A refinement pass over Studio, Settings, Help, the kiosk and the widgets.** Widget text grows with the frame: at 4x4 the main number and body text scale up, at 2x2 the main number fills the top half, and list rows fill the height. Rings, sparklines (with gridlines and a Peak/Avg/Min row) and units look the same across widgets. ServiceHealth, StatusTracker, Thermals and SteamNews lead with a summary number at 4x4, bar widgets in square frames stack into tiles, and the Audio and OBS buttons and the mixers share one design.
- **The kiosk island fits the panel.** It sizes itself from the window, takes the skin's colour and can be placed as part of the skin or as an overlay. Frames sit a little in from the display edge, with a per-screen option to touch the edge. Saved islands and status bars stay as they were.
- **Settings pages share one layout.** Every page uses cards with one heading style, Studio is split into **Canvas** and **Panels**, hints show as text, and the search box can be focused. Help opens on task paths; every article is still in the sidebar and in search.
- **Studio is tidier.** Screens cards draw the screen's layout until a screenshot exists, and a screen with several pages shows a strip of page maps that opens Edit on that page. The command palette is grouped, with recent items and key hints. The Add panel puts InfoPanel items in a chip next to All, and the Layers list is quieter.

### Fixed

- The kiosk status bar no longer cuts its readings to "14..." when there is room for them.
- Network Adapters' compact tile now blurs the IP when **Hide IP** is on.
- Mixer faders work from the keyboard, and a mixer that can't write can't be reached by keyboard either. **Ctrl+L** and **Ctrl+H** in Layers act on the focused layer.
- Drive Space draws healthy drives in the accent colour by default; **Neutral below thresholds** turns the grey back on.
- Settings' Agents, Diagnostics, Logs and Touch pages, and the touch overlay, draw their tile, chip and hover backgrounds again.
- **Limit blur** now caps every blur on the kiosk, including alerts, badges, panel titles and the island.
- Units are drawn smaller than their values in every stat (CPU, GPU, FPS, Storage Health, Power Draw, Menu Bar and Audio Meter).
- Studio's theme thumbnails show skins and skin surfaces, and a mixer's LCD set to Auto follows the widget's surface rather than the OS.
- Widgets re-render less on each data update when their look hasn't changed.

## [1.3.1-beta.7] - 2026-11-02

### Changed

- **Easier to read and to use without a mouse.** Faint and hint text across Studio, Settings, Help and the widgets now meets contrast guidelines, and control borders and focus rings are easier to see. Arrow keys move through radio, tab and segmented groups; dialogs keep focus inside and return it when they close; the layer list and the command palette work with screen readers; and Windows High Contrast mode shows switches and selected items. Reduce motion in Windows now stops animations everywhere, and a background video shows a still frame instead.
- **One type scale.** Studio, Settings and Help share one set of text sizes, corners and control heights, widget text is never smaller than 11px, and Settings and Help fold to an icon rail in a narrow window.
- **The kiosk tells you what it's waiting for.** It says when it's waiting for data or when the Data API is disconnected, instead of staying blank. Page dots can be tapped, and a Pause/Play button appears when you touch the screen or press a key.
- **Bigger widgets use their room.** At 4x4, Calendar, Notifications, CPU and GPU Monitor, Disk I/O, Uptime and more show extra detail instead of empty space. Sparklines can mark their lowest and highest points, Calendar rows size to fit, and nixie numerals get a stroke and glow.
- **Widget settings are easier to find.** A widget's own options, such as the Stream Deck's key look, Now Playing's blurred cover and the scrims, moved from **Style** › **Widget colors** to **Show**. Your saved settings don't change.
- **Clearer messages.** Empty states say what to do next, and a failed update says whether checking, downloading or installing went wrong.

### Fixed

- Settings no longer turns black when it can't load its settings.
- The import dialog asks before discarding unsaved changes.
- FPS widgets show "–" instead of "0" while there's no 1% low reading yet.
- When the dashboard server stops answering, the Stream Deck widget says it's reconnecting instead of showing stale keys, and lets go of a held key. Two fingers on one key no longer send it twice, and a refused action shows a plain message.

## [1.3.1-beta.6] - 2026-11-01

### Added

- **An Elgato Stream Deck widget.** It is a virtual Stream Deck on your screen: its keys, titles and icons come from the Stream Deck app, and a tap runs the real action. Turn it on in **Settings** › **Connections** and confirm the pairing code in the Stream Deck app, then pick or create a device in the widget's settings. Each widget has its own device, the grid can be anything up to 8×8 and a page row (or a sideways swipe) changes page. The widget's **Skin** styles its keys, not its frame: under **Style**, pick the key style, a frame round each icon, an icon overlay (the skin's edge, a sheen or a glow) and how strong it is, and the pressed effect.

### Changed

- **The old Stream Deck widget is replaced.** It only mirrored a physical Stream Deck through the InfoPanel plugin, read-only. Screens that use it keep the zone, now as the Elgato Stream Deck widget with no device chosen yet: pick or create one. Its profile and label switches are gone.

## [1.3.1-beta.5] - 2026-10-31

### Added

- **A Stream Deck screen, and the widgets to run it.** The **Stream Deck** template puts OBS control, live chat and a sound mixer on one wide touch screen. The widgets are in the Library too: **Stream Control** (scenes, a live tile with the time on air and viewers, mic and replay), **Stream Chat** (Twitch, YouTube or both), **Stream Mixer** (Windows audio or Elgato Wave Link faders), and the small **OBS Button**, **Audio Button** and **Audio Fader**. Studio now controls Windows audio, Wave Link and OBS. Connect them in the new **Settings** › **Connections**, which also holds Twitch and calendar sign-ins. YouTube needs your own Google API client, set up there; the page walks you through it.

## [1.3.1-beta.4] - 2026-10-30

### Added

- **Touch panels (experimental).** A USB touch display can now drive the kiosk on it without Windows ever seeing a touch: touching it never moves the mouse or takes focus from the game or app you're using. Turn it on in **Settings** › **Touch**, give the touchscreen the WinUSB driver once (the page walks you through Zadig), press **Set up panels…** and tap the circle on each touch display, then open the panel's kiosk URL in an InfoPanel web page profile that fills that display. Taps work on widgets as clicks, a two-finger swipe changes page and a three-finger tap shows a touch status strip. Pair, Calibrate and Identify run on the panel's own screen, virtual panels replay recorded touches for trying it without hardware, and a touchscreen can be given back to Windows from the same page. Built on [touch-kit](https://github.com/F3NN3X/touch-kit).

## [1.3.1-beta.3] - 2026-10-29

### Fixed

- **Web Page shows sites that refuse to be framed.** Sites such as vg.no and reddit.com showed the browser's "refused to connect" page in a Web Page widget. In the desktop app they now load, as in InfoPanel's own web view. A browser on another device can't show them, so the widget says there that the site doesn't allow being shown inside another page and that it shows in the desktop app.

## [1.3.1-beta.2] - 2026-10-29

### Added

- **A troubleshooting report for bug reports.** **Data** › **Report** copies or saves a report of the app, Windows, WebView2 and InfoPanel versions, whether the Data API answers, which sensor each widget reading uses and its value, the screens and widget kinds counted, and every hardware reading with its value. It leaves out anything about you: names, IP addresses, folders, plugin entries (now playing, calendar and the like), text values and network adapter readings.

### Fixed

- **GPU Monitor, System Overview and Menu Bar label the GPU's hot spot right.** Their **Hotspot** stat showed the memory junction temperature; it now shows the card's hot spot where the card reports one, and **Memory** with the junction temperature where it doesn't.
- **With integrated graphics beside a card, the widgets read the card.** The GPU widgets, the built-in panels and InfoPanel templates took the first GPU in name order, which could be the CPU's Radeon or UHD graphics; they now take the card with the most memory and never integrated graphics while a card is there.
- **VRM temperature and CPU fan read any board.** CPU Monitor, Fans, Thermals and the InfoPanel Fans module looked for one ASUS board's sensor names; they now find the VRM and CPU fan on other boards' sensor chips and from HWiNFO.
- **More HWiNFO readings reach the widgets:** the GPU's memory total (worked out from its use), its total power, per-core voltage, drives' host reads and writes, and virtual memory.
- **Core Heatmap's InfoPanel export binds each core to your CPU's own sensors**, not AMD's key shape on an Intel PC or with HWiNFO.
- **The troubleshooting report hides HWiNFO readings you renamed.** A renamed reading's name and key could say something about you; the report lists it as a numbered reading without its name.
- **Hardware widgets work with HWiNFO alone.** On a PC that runs HWiNFO and not LibreHardwareMonitor, the CPU, GPU, memory, drive and network widgets (and the built-in panels) were empty; they now read HWiNFO's sensors: CPU load, temperature, power, clocks and threads, GPU load, temperature, power, clocks, fans and memory, RAM, drive activity, temperature and life, and each adapter's traffic. Where LibreHardwareMonitor has a reading, its own is used.
- **CPU Monitor shows 12th- and 13th-gen Intel CPUs, and Network Traffic an adapter named Wi-Fi.** The widgets only drew CPUs whose name starts with AMD or Intel and adapters named Ethernet, WiFi and a few others, so a "12th Gen Intel Core" CPU and Windows' default "Wi-Fi" adapter showed nothing.
- **Core Heatmap and CPU Monitor read per-core clocks, power and voltage on Intel too**, not only AMD's sensors.
- **KPI Tiles' download reads your busiest adapter**, not only one named Ethernet.
- **The built-in panels and the sample layout bind to your hardware.** They were bound to the sensors of the PC they were made on (a Ryzen 9 9950X3D, an RTX 5090, an Ethernet adapter and one weather place); adding one now picks the same readings of your CPU, GPU, busiest adapter and your weather place.
- **The troubleshooting report leaves out drive serial numbers.** HWiNFO puts a drive's serial and an adapter's name in its keys; the report lists those readings by the reading's key and a device number.
- **Copy diagnostics summary leaves out your user name and addresses.** It no longer includes the logs folder (which holds your Windows user name) or the server's IP address, only whether the server listens on this PC or the network; a server message has user folders and IP addresses taken out.
- **Intel CPUs show their package power, clock and temperature.** The widgets looked for AMD's sensor names, so on an Intel PC the power draw, the clock and, in Vitals, Thermals, Glance and the Status Bar, the CPU temperature stayed empty though the Data tab had them. Every widget now finds them by role: Intel's **CPU Package** temperature and power, and the average of its per-core clocks (Intel has no average sensor). CPU Monitor's per-core bars read Intel's thread and E-core loads, and its **Tctl/Tdie** stat reads **Package** on Intel.

## [1.3.1-beta.1] - 2026-10-29

### Fixed

- **A screen file keeps its theme, groups and InfoPanel page data.** Importing a screen dropped the theme it had applied (so Update and Reset didn't reach it), its pages' groups and snap setting, and an InfoPanel page's profile settings. They come in now, and so does a duplicated screen's link from the theme to the widgets it recolored.
- **The theme toast counts the right widgets.** "N widgets keep their own look" was counted before the theme landed, so a widget whose color the variant recolored was still counted; it is counted on the new look now.
- **Reset after the 1.3.0 screen update takes back a theme's widget colors.** A screen with a look of its own lost the record of what the old All screens theme wrote into its widgets (a variant's colors and card opacity), so **Reset to ‹theme›** couldn't put them back. A config updated from now on keeps it.
- **The island look buttons show the look the island has.** A look's button lit only when every field matched, the background and text colors included, which a black or theme pill never draws; it now compares only what is drawn.
- **An old screen file says when its look stays behind.** A screen saved before 1.3.0 that took its whole look from All screens imports with the built-in look, since the file never held it; the import now says so and points to Theme.

### Changed

- **US spelling in the last places that had UK spelling:** the widget inspector's **Behavior** tab, **Optimize** and **Optimize images** in the Library, **License** in Fonts, **Align centers**, the gauge part **Center icon**, and Help.

## [1.3.0] - 2026-10-29

Everything since 1.2.0, gathered from the 1.3.0 betas below.

### Added

#### Upgrading your screens
- **The studio asks before it updates your screens to a new format.** When this version stores screens in a newer format, the app opens the studio at launch and shows *Your screens need an update*. **Update now** saves them in the new format; the old `config.json` is kept first as `config.backup-before-v<N>.json` beside it, and the message says where. Nothing is saved before you click it. An older version can't save over the updated screens, so to go back, restore the backup.
- **Screens and configs from an older version import, one way.** A screen or config file saved by an older InfoPanel Studio is updated on the way in, and the import says so (*updated from an older version*). A file from a newer version is refused with a note to update InfoPanel Studio.

#### A new studio layout
- **The studio has a labelled rail.** **Edit**, **Theme**, **Library**, **Gauges**, **Data**, **Alerts & Island**, **Help** and **Settings** are full views, with **Screens** at the top. The title bar holds the screen and page switcher, the command palette, **Import**, **Export**, **Live** and **Save**, and a status bar shows the Data API (with its response time), the server, the kiosks, updates and whether your edits are saved. The studio opens on **Screens**.
- **It fits narrow windows and phones.** Under 1280 px the left panel starts closed. Under 960 px the rail is icons with tooltips and the inspector is a card you can drag. Under 600 px the rail is a bottom bar and the inspector a bottom sheet.
- **A new first-run setup.** It fills the window and has five steps: Welcome, Data checks, Your screen, Start and Finish. The data checks test each link from InfoPanel to your screens in order (installed, running, a build with the Data API, the Data API on and answering, sensors found, readings that change, Studio's own server), and a failing check opens numbered steps in InfoPanel's own setting names, some with a button such as **Start InfoPanel**. **Continue without live data** carries on. **Another PC** checks a Data API on another machine.
- **Your kiosk address with a QR code** in the setup, to open your dashboard on a tablet or phone, with **Copy** and **Open in browser**. **Run setup** in Settings › General runs it again and keeps your screens; Help's **Run setup again** opens it too.
- **One door in, one sheet out.** **Import** accepts a config backup, a screen, an `.infopanel` file, a gauge, a frame sequence, an image, a video or a font, from the button or dropped anywhere in the studio. **Export & back up** has **Save backup**, **Export this screen**, **Export a page for InfoPanel** and **Export a gauge**, each with **Copy JSON**. Replacing everything backs up first by default.
- **Live** controls the kiosks right now and never saves: show a page, pause rotation, dim, mute alerts for an hour, the Dynamic Island, **Reload all kiosks** and **Open kiosk view**. The page tabs show which page the kiosks are on.
- **A hand tool pans the canvas at any zoom.** Drag with the middle button, or hold Space and drag. Fit puts the page back in the middle.
- **Help is a window of its own.** The **?** on the rail, a Help item in the tray and F1 open it with searchable articles; F1 opens the article for what you are doing. Help was checked against the app's current menus and labels.

#### Screens
- **Screens is one manager for every screen and saved InfoPanel profile.** Cards have thumbnails and a kind badge, with search, a filter (All, Studio, InfoPanel) and sorting by last edited, name, size or your own order. Rename, Duplicate, Export and **Copy kiosk link** are on each card's menu (or right-click), and Delete names what goes and offers **Undo**.
- **Named displays.** A kiosk link can carry `?display=hall`. Screens then lists each display with its online state, last seen time and address, and a picker that sets its screen from the studio. Links without a name work as before.
- **The startup screen is a setting.** **Settings › Dashboard › Startup screen** picks Best fit for the window or one screen. A screen's **Shown on** panel links to it.
- **New screen is one page.** Templates sit on the left and a panel on the right shows the one you picked: a preview fitted to its shape, the size, the colors, the sensors and the name. **Screen** and **InfoPanel profile** at the top switch what it makes. The gallery shows every shape at once, with search by name, widget or sensor, color dots, sensor counts on the cards, and the last three templates you used.
- **Templates come at the size they are made for, and fit it.** Each template brings its own size, and the text and readings inside it follow the screen's size from 60 % to 160 %. Sizes are grouped by shape (Standard, Wide, Strip, Tall), and five sizes joined the presets.
- **Screen templates.** Seven starters (General, Gaming, Work, Hardware, Streaming, Minimal, Status bar) and 17 native versions of the InfoPanel templates (Graphite, Glass, Neon, Paper, Mono, Terminal, Clock, Cores, Deck, Meters, Orbit, Tower, Ticker, Readout, Console, Frost Bar, Quota), each with the palettes of its original. A reading a template asks for that this PC doesn't have is filled from a similar one or left out.
- **Pages show whether the screen is for Studio or InfoPanel.** The page tabs end with **Made for** and the Export check pill, and the title bar tags a screen **Imported from InfoPanel** or **Screen**. The kiosk chip ("Kiosks show Main · rotation paused") is in the status bar and opens Live.

#### Edit
- **One editor for screens and InfoPanel profiles.** Design is now **Edit**, and it edits a grid screen or an InfoPanel profile with the same rail, Layers and Add tabs, page tabs and inspector, and one undo history. InfoPanel profiles are in **Screens** with an **InfoPanel** tag. Page settings (click an empty part of the canvas, or choose **Page settings** in a tab's menu) hold name, size, columns × rows, gap, theme and rotation.
- **A new Add panel.** Widgets, Panels and Layouts have their own tabs, with category chips, search over names, summaries and synonyms (`/` to search), and a live preview on hover. Widgets, InfoPanel items and elements are tiles with a details card. A widget with several layouts lists each view as its own entry (Weather · Forecast, Now Playing · Vinyl), **Recently used** keeps the last four additions, and adding puts a widget in the first free spot with an **Undo** toast.
- **Fill a blank zone.** Select one and the widgets that fit exactly are marked **Best fit**. While dragging, the outline snaps to the grid, shrinks to fit and turns red where there is no room.
- **One Layers tree for every page.** Widgets, InfoPanel items, elements and groups are listed together, top first. Drag rows to reorder or into a group, rename with double-click or `F2`, and use the layer menu (or `Ctrl+]`, `Ctrl+[`, `Ctrl+G`, `Ctrl+L`, `Ctrl+H`) for order, group, snap to grid, lock, hide, duplicate and delete. Layers works from the keyboard.
- **Groups mix widgets and items.** Shift or Ctrl click selects both, a selected group shows one box on the canvas, and the Group inspector has **Select contents** and **Ungroup**. A click selects the outermost group; a double-click selects the part.
- **InfoPanel items go straight onto a screen's page.** Items and elements snap to the cells; hold `Alt` to place one at the exact pixel, on top of a widget if you like. Arrows move a cell and `Alt`+Arrows nudge 1 px. Studio widgets stay on their cells.
- **Align, distribute and multi-edit.** `Shift`-drag over empty grid selects every zone the box touches. **Align and distribute** (right-click menu, command palette, `Alt+A`, `Alt+D`, `Alt+W`, `Alt+S`, `Alt+Shift+H`, `Alt+Shift+V`) aligns, matches sizes and spaces evenly, and the inspector marks a setting **Mixed** where selected zones differ. A change that would overlap or leave the grid is refused.
- **Save to Library from a page.** Select widgets, items, elements or groups and press `Ctrl+Shift+S` (or **Save to Library** in the layer menu). It goes to the Library's Components keeping places, settings, names and groups, with only the files it uses. Dragged back onto a page, it lands as a group on the nearest free cells.
- **Components.** Reusable pieces kept in the Library, with the files, palette colors and sensor roles they use. Dragged into an InfoPanel profile, a component merges its items where you drop it; sensors the PC doesn't have are matched by role, then Remap.
- **A calmer canvas.** A hidden widget isn't drawn in Edit, a locked widget can't be dragged or resized, empty pages say **Drop widgets or InfoPanel items here**, and a widget this version doesn't have shows as a grey "Widget not available in this version" box and is kept. Short messages appear at the top centre of the canvas instead of covering the title bar.
- **Design preview data.** The canvas can show a snapshot of the sensor values instead of live data: *Frozen*, or *Frozen when unfocused* (the default: live while you work, frozen a minute after the studio loses focus). The zoom bar shows "Frozen · HH:MM" with Refresh (Shift+F) and Go live.

#### InfoPanel profiles, import and export
- **An InfoPanel editor inside Edit.** Add lists InfoPanel's 14 item kinds plus elements: Ring, LED bar, Card, Glow, Divider, Icon, Cores, Sparkline, Row, Rows, Graph stack, Dual graph, Double ring, Drives and Shadow text. Items snap with guides, align and spread across a multi-selection, and take their colors from a per-profile palette (Accent 1 to 3, text, sub-text, track, card, warning, critical).
- **A sensor dropdown for items.** A searchable list of the Data API's sensors, grouped by source and device with live values, binds an item natively so the `.infopanel` file reads that sensor. HWiNFO sensors show under the device HWiNFO reports (needs an InfoPanel build that lists them).
- **New InfoPanel profile** starts from Blank or from templates (Graphite, Glass, Neon, Paper, Mono, Terminal, Clock, Cores, Deck, Meters, Orbit, Tower, Ticker, Readout, Console, Frost Bar, Quota), each with color sets and a live preview. A template binds to this PC's sensors, leaves anything it can't find unbound, and lists every sensor at Create so you can change one first. The Clock template counts seconds from InfoPanel's clock plugin.
- **The Export check.** On a screen made for InfoPanel, a button counts the parts that export as is, are approximated, become a picture or are left out. Every part carries a mark in its corner, Layers and the inspector mark settings InfoPanel can't draw, and the Export window lists the same check. The zoom bar's **Studio | InfoPanel** draws the page the way the export makes it.
- **Studio widgets on InfoPanel profiles.** A Studio widget goes anywhere on the canvas and exports as **Recreate** (a picture of the widget with InfoPanel's Gauge and Sensor items on top for live values), **Snapshot** (a picture) or **Leave out**. Screens you exported before will export differently; an imported profile you haven't edited exports exactly as before.
- **Convert dashboard widgets to InfoPanel (experimental).** Right-click a zone for **Convert zone to InfoPanel…**, or convert a whole screen from its card menu or the command palette. A report lists what each widget became.
- **Export badges and a closer `.infopanel` file.** Elements are marked Native, Baked or Approximated with the reason. Profile.xml follows InfoPanel's own export, a remapped sensor survives export, `_valueType` is written, and image and gauge-frame URLs InfoPanel would ignore are refused. The Export window names fonts the other PC needs and which sensor sources the profile reads.
- **Imported profiles open and edit more faithfully.** Text takes the weight of its style, a font InfoPanel can't answer for draws by its name, and plugin sensors renamed in a later version are found by id and name. **Leave N unresolved unbound** saves clicks in Remap, the Import door has **From InfoPanel on this PC…**, and Reset to automatic in Remap restores the original sensor.
- **Your own icons, drive icons, glow and blur.** An Icon or Drives element can show an image or SVG from My library, and the Drive Space widget has **Drive icons**. Text and Value items have **Number glow** and **Letter spacing**, rings can have a **Face** (Hex, Dots, Grid, Carbon), and a Card has a **Background blur** (baked into its image on export, badged Approximated).
- **Gauge editor and Sparkline additions.** Sparkline draws a histogram and has a fill opacity, Ring and LED bar take colors by value, and Bar has a rounded gradient look.
- **Sensor roles for templates.** FPS, 1% and 0.1% low, frame time, VRAM, GPU clock and fan, RAM total and free, disk free, busiest CPU core, CCD temperatures, 12V rail, UPS power and memory speed are found by role.

#### Themes, palettes and skins
- **Theme edits the live look of one screen.** Each screen owns its look: theme, corners, background, page font, fine-tune and performance. The header reads *Live look of* a screen and page, and a theme card shows the theme's name, where else it's used (or **Custom look**), and a **⋯** menu with **Reset to ‹name›**, Rename, Duplicate and Delete. **Palette**, **Skin**, **Corners** and **Background** each open their own picker.
- **Switch theme.** Filter All, Saved, Templates or Light; each screen template is one row with its variants as chips. A theme brings its background unless you tick **Keep my background**. Applying a theme adds to your look: it sets the palette, skin and corners and replaces only the style values the last theme set, so values you changed since stay. The toast says what changed, with **Reset to ‹name›**.
- **Apply to other screens…** gives several screens the same theme in one undo step. The command palette has **Apply theme: ‹name›**, **Apply theme, keep background: ‹name›** and **Apply theme to all screens: ‹name›**.
- **Update ‹name› updates everywhere the theme is used.** A bar in the preview's header, beside the zoom, offers **Update ‹name›** (naming the other places that change) or **Save as new**. **Save as Theme** makes that level use the new theme.
- **Fine-tune sections** are Colors, Text, Shape & spacing, Surface & border, Units & format, Thresholds, Motion and Custom CSS, each with a one-line summary. A page lists every section, and **Change here** makes one its own. Chips say **Changed here**, **From theme**, **From ‹screen›**, **Built-in** and **Locked**.
- **A zoomable preview that shows what differs.** The preview fits the screen (**Fit**, − / +, **100%**), lets you look at any page, and tags widgets that don't follow the level with **N widgets differ · hide tags**. Click a widget for **Use theme's value** and **Open in Edit ↗**, or **Make all follow**.
- **Palettes.** A palette brings its accent, so picking one after a theme changes the colors you see (Zinc and the other greys keep the screen's). **+ Save current colors as a palette** keeps your 19 colors under **Yours**, and the picker lists the palettes of the template themes, each with its accent, tagged *Theme*. Every template look, and each of its palettes, is a theme under Switch theme › Templates.
- **Number glow.** Style › Text has **Number glow** (Auto, Off, Soft, Strong) and a glow color, for the theme, a page, a zone or one widget.
- **Library skins, themes and templates.** Skins, screen templates, InfoPanel templates, island looks and built-in fonts are listed in the Library tagged **Built-in**. A skin applies to all screens, a screen or a page and duplicates into a theme of your own.

#### Library
- **The Library has everything, and says when something is old.** Collections for Skins, Screen templates, InfoPanel templates, Island looks, Built-in fonts, Components and saved InfoPanel profiles sit beside panels, gauges, media and fonts. Items saved by an older version carry an *Older version* badge, with **Update all** and a per-item **Update** that first keeps a copy named *(before update)*.
- **Every upload is in My library.** Images and videos uploaded before the Library, or straight into a background or image widget, are added when you open it. A background's image and video pickers list only My library's backgrounds, and an upload from the picker is added to My library too.
- **Not used and safe removal.** **Not used** lists files no screen shows, with **Remove these files…** after a confirm. A file a screen uses can't be removed, and removing a library item asks first and deletes its file when nothing else uses it.
- **Cards you can act on.** Right-click menus, Delete on a focused card, rename in place, and **Select** to delete several at once; the Library detail pane animates the selected gauge and plays the selected video.

#### Gauges
- **Gauges in the Library are drawn from their spec**, and the gauge editor has **Save as new** next to Save. Save to library on a gauge placed on a screen updates the library item it came from instead of making another each time. Gauge cards have a right-click menu (Open in editor, Add to canvas, Duplicate, Export, Rename, Delete from library).

#### Alerts and Dynamic Island
- **Alerts & Island has Rules, Island, Defaults and History tabs.** The Dynamic Island is set per screen and its preview is the real island, following every setting as you change it. **Preview an alert** plays in it.
- **A sensor alert can watch several sensors**, each with its own condition. It fires when any one holds and names the sensors that fired (`{sensor}` is a new text token). An app-notification alert is titled with the app's name and carries the notification's own title and message.
- **The six island looks are buttons** at the top of **Look** in Alerts & Island › Island: **Frosted pill**, **Light pill**, **Match theme** and the others, applied to the screen in one undo step.
- **Control actions for Stream Deck and other remotes.** **Mute alerts** for 1 to 1440 minutes, and **reload kiosk**, **dim the screen** and **show or hide the Dynamic Island**, through the control API. None of these touch `config.json`.

#### Widgets
- **Status Bar widget.** A one-row bar with left, centre and right slots holding the logo or your text, date, time, weather, CPU / GPU / memory, temperatures, network, disk, volume, battery, now playing, uptime and more. Views: Edge, Pill, Islands, plus **Meters**, **Orbit** and **Ticker**. It leaves a gap for the Dynamic Island, drops the least important item when narrow, and its text follows the bar's height.
- **Weather: Glance and Week views, Meteocons icons and animated backgrounds.** Glance is a big icon with temperature and place; Week lists the next days. Weather and Forecast can draw Meteocons (Fill, Flat, Line or Monochrome), and an opt-in rain, snow, hail, thunder, fog, cloud, wind, sun or moon effect sits behind every view. Both use more CPU and GPU on the kiosk.
- **Countdown widget.** Counts down to an event, or up from it, with Inline, Tiles and Big number views and native date and time pickers.
- **Day Planner, Radial Clock Stack and On-Air Beacon.** Day Planner puts today's calendar events on a time rail with a now line and a weather band; Radial Clock Stack shows rings around the time; On-Air Beacon shows LIVE, REC or Off air from OBS.
- **History and analysis widgets.** **Bottleneck Lens** names what holds a game back, **Frame Histogram** bins frame times with the 1% and 0.1% lows, **Session Stats** keeps min, average, max and time above a level, and **Threshold Timeline** draws a lane per sensor over the last few minutes. Their history lives in the page only: a reload starts it again.
- **Coding Agents: Summary and Limits views.** Summary lists plan limits with reset times, today's tokens and the sessions; Limits is the limit bars alone, larger.
- **Drive Space: Segments and Bars views, and System Overview: Graphs and Gauges views.** Each is its own entry in Add. System Overview picks which drive and network adapter it reads.
- **Sensor Value gets Line and Figure displays**, the Clock a Line face, and a size like 5,414 MB reads as 5.3 GB.
- **Pick audio devices, inputs and outputs, in every audio widget.** Audio Meter, Meter Bridge, Volume Mixer, Visualizer, Now Playing's visualizer and Wave Link have a device list you can tick several from, and **Show** (All devices, Outputs or Inputs). Inputs need InfoPanel.AudioMeter 1.5.0.
- **Scroll when too long, and .NET formats.** Text can scroll when too long, and Clock widgets set to Time or Date take a .NET **Format** (`hh:mm:ss tt`, `dd/MM/yyyy`). Scrolling text and date and time formats now import natively from InfoPanel.

#### Desktop app, updates and settings
- **Settings is its own window**, with **App** (General, Server, Coding agents, Updates), **Dashboard** (frame rate and animations, clock and date, kiosk behaviour, **Reset everything…**), **Studio** (editor preferences), Diagnostics, Logs, About and Changelog, with search. Open it from the rail, `Ctrl+,`, the command palette or the tray. Dashboard settings apply at once with no Save.
- **Updates have a Stable | Beta channel and download in the background.** A check, download with progress, cancel and install flow. Beta releases are prereleases, and on Stable, Settings › Updates shows the newest beta with **Switch to Beta and check**; Stable never downloads a beta.
- **The Changelog page lists the last 10 releases**, with a link to all releases on GitHub (also in the Settings sidebar).
- **Server control.** The server can be stopped and started from the tray and settings, "Start the server on launch" can be turned off, bind errors are recognised (port in use with the first free port suggested), and the window shows a start page with a Start button while it is stopped or failed.
- **Open the studio in Microsoft Edge or your browser.** Settings › General › Window › Open the studio in: the app window (default), Edge in app mode, or the default browser. With Edge already open this saves most of the studio's memory.
- **More window and app settings.** App zoom (`Ctrl +`, `Ctrl -`, `Ctrl 0`), auto-restart after a crash, remembering window size, and **Release the hidden studio** (page closed after 10 minutes in the tray, or 1 minute, an hour, never). **Refresh the Studio** reloads it after saving to give back memory, and **Open WebView2 task manager** is in Diagnostics.
- **Kiosk view in the desktop app** resizes the window to the shown screen's exact size, with a strip at the top edge for Back to studio, Minimize and Close. The app shows only its own right-click menus.
- **Performance settings.** Frame-rate cap and Motion per screen or per kiosk (`&fps=`, `&animations=0`, `&motion=`); **Rendering options** in Settings › Dashboard › Performance (Ring glides, Limit blur, Blur inside widgets, Live graph glow); and **Refresh kiosk pages** once a day at about 04:00.
- **Debug-mode extras.** With debug mode on, the server serves Widget QA at `/widget-qa` and the InfoPanel lab at `/lab/`, with links in Settings › Diagnostics. Developer tools are available in debug mode only.

### Changed
- **Screen is the word for a profile.** **All screens** replaces All profiles, Global and General; **Panel**, **Theme** (a saved whole look), **Style** (one widget's look) and **Skin** have one meaning each. Widget Styles are renamed Follow theme, Matte dark, Matte light, Frosted and Monochrome. US spelling is used across the studio.
- **All screens is gone.** Theme, corners, background, page font, fine-tune and performance are set per screen. Settings › Dashboard keeps the clock, seconds, date locale, cursor, page dots and kiosk refresh. Your screens look as before: the studio copies the old shared look onto each screen the first time it opens, after keeping the old file as a backup beside `config.json`.
- **Widgets grow with large zones and readings fit their box.** Text, numbers and graphs in a large zone grow up to two and a half times. **This changes how existing screens look:** large zones now show bigger content, while small and medium zones look as before. The Sensor widget fits its number to the box, and short and tall zones got small fixes (Clock, OSD strip, System, process list, Now playing).
- **A smaller, faster kiosk and studio.** A kiosk screen downloads only the widgets it shows (342 KB to 248 KB gzipped on first draw, 27 % less), the page carries about 200 KB less script, and the older-config update steps load only when one is opened.
- **Less CPU, GPU and memory.** The dashboard server runs inside the app instead of as a separate Node process (about half the memory, 41 MB against 82 MB), and `node.exe` is no longer bundled, so the installer and installed app are about 80 MB smaller. Kiosks and the studio draw fewer frames when nothing moves, blur is skipped over a solid background, weather effects and visualizers cap at 30 fps, and the studio slows to 5 frames a second a minute after it loses focus. Coding agent hooks start about eight times faster (about 6 ms per event instead of 50), and the app moves existing hooks over on its next start.
- **The hidden studio gives back its memory**, and a hidden or minimized studio no longer keeps rendering.
- **Editing from other devices is off by default.** A server on the local network lets other devices view the dashboard and kiosks, but only this computer can change the config and integrations; turn on **Allow editing from other devices** in Settings to change that. Stream Deck and kiosk control are unaffected.
- **The studio pages carry security headers**, and the image proxy refuses private-network addresses, including on redirects.
- **Edit's page settings replace Grid and Free.** There is one kind of page. Your screens are updated once: a Free page becomes a normal page with its widgets back on their cells and its InfoPanel items at the same pixels, in a group; an imported profile keeps every item where it is. Nothing is removed.
- **The Library is one Library.** Themes, palettes and skins are in Theme (a row at the end of the Library sidebar opens Theme); saved Styles stay in the Library. Island looks moved into the island settings.
- **The default skin is called Default everywhere**, and skins are spelled the same everywhere (**TUI**, **HUD**). Nothing changes on screens you already have.
- **Converting to InfoPanel is experimental.** Convert zone and Convert screen say so; the conversion stays as it is.
- **The Changelog and Help describe the new studio.** Every article was read against the current menus and labels, and the README was rewritten.

### Removed
- **The bundled Node and the Server setting.** The app no longer ships `node.exe`, and Settings › Diagnostics › Server is gone: only the app's own server exists. `npm start` and `start-dashboard.bat` run the same server from source and need Rust (stable).
- **The Profiles, Alerts and Island drawers, the Follow bars and Pin for editing** are gone; their contents live in Screens, Theme, Settings, Data and Alerts & Island.
- **The separate InfoPanel editor, the Layout switch and Free pages** are gone; one editor edits both.

### Fixed
- **Panel widgets draw in the accent.** A panel's sparkline, gauge, bar, shape and title dot with no color of their own drew near-black. DiskIO, Network throughput and Storage health draw their write / upload line from the accent instead of a fixed violet.
- **A skin applied to a page from the Library shows**, and duplicating a built-in palette makes a palette rather than an empty theme.
- **An item placed freely keeps its shape.** An InfoPanel item you moved with `Alt` no longer jumps to whole cells the next time you drag it.
- **The studio window no longer stays black after WebView2 crashes.** It is rebuilt and shown again (at most once a minute), and the desktop studio reloads itself if its page crashes or hangs.
- **The studio no longer flashes a white window** when the app starts or when you open it from the tray, and Settings and Help open without one.
- **Links in the studio open in the browser again.** The shell had refused them with a "not allowed by ACL" error.
- **Images, videos and SVGs couldn't be removed** from the Library because the check counted the item's own file as in use.
- **Audio Meter's Volume bar and mute marker never showed for the default device**, and its Auto now says it meters the default device.
- **Frame Pacing and the FPS widget's frame-time graphs** no longer jitter, flatten on loading spikes or bend into odd shapes; a slow frame now rises, as on RivaTuner's graph.
- **Calendar events on the 31st (or 29 February)** kept repeating only until the first month without that day. They now skip such a month and carry on.
- **A kiosk no longer starts on its local copy of the layout.** It waits for the server's config before it draws, instead of briefly showing the defaults and connecting to the wrong Data API address.
- **Monochrome Meteocons icons** showed as a solid square in the installed app and now draw in the text color.
- **The font list cache and the coding agents' settings files are written atomically**, so a crash can no longer leave a cut file.
- **Sensor roles and drives found in HWiNFO** when LibreHardwareMonitor has no such reading, and HWiNFO's temperatures no longer show "Â°C".
- **A restore waits for the backup it takes first**, and stops without replacing anything when the backup cannot be saved.
- **Updates leave no old files behind.** Installing over an earlier version clears the old bundled Node folder and web files first (about 90 MB on an install that started before this release).
- **The Studio window no longer scrolls** with the Add panel open, and a ResizeObserver notice from the terminal skin is logged as a warning.

## [1.3.0-beta.42] - 2026-10-29

### Fixed

- **A theme picked after a palette changes the colors again.** The accent a palette brought counted as a change of the screen's own, so every theme picked after it kept that accent and the screen stayed the palette's color. It now counts as part of the theme, and the next theme replaces it. A screen that picked a palette in 1.3.0-beta.41 still holds that accent as its own: **Reset to ‹theme›** in the theme card's ⋯, or **Reset to inherited** on Colors, clears it.

## [1.3.0-beta.41] - 2026-10-29

### Fixed

- **Picking a palette after a theme changes the colors you see.** A theme's color (cyan for Gaming, amber for Terminal · Amber) is its accent, which a palette never touched, so a palette pick after a theme seemed to do nothing. A palette now brings its accent: a theme's palette the theme's accent, one you saved the accent it was saved with, Ocean and Forest their own color, while Zinc and the other greys keep the screen's. The glow, number glow and border colors that matched the old accent follow. The theme palettes that differ only in accent (Graphite · Amber, · Teal, · Violet) are now listed apart.

### Changed

- **The Update bar sits in the preview's header**, beside the zoom: "Changed here. Updating ‹name› also changes ‹places›." with **Update ‹name›** and **Save as new** (or **Save as theme**) no longer pushes the theme card down.

## [1.3.0-beta.40] - 2026-10-29

### Added

- **The Library says when an item was saved by an older version.** InfoPanel profiles, components and gauges saved before this version carry an *Older version* badge, and the Library shows how many there are with **Update all**; each one's details have **Update**. Update saves the item in today's format and first keeps a copy of it as it was, named *(before update)*. An older item still works as it is, so updating is up to you.

### Changed

- **Screens and configs from an older version import, one way.** A screen or config file saved by an older InfoPanel Studio is updated on the way in, and the import says so (*updated from an older version*). A file from a newer version is refused with a note to update InfoPanel Studio. The update steps for older configs now load only when one is opened, so the kiosk and the studio start with less to download.

## [1.3.0-beta.39] - 2026-10-29

### Added

- **The studio asks before it updates your screens to a new version.** When a new version stores screens in a newer format, the app opens the studio at launch and shows *Your screens need an update*. **Update now** saves them in the new format; the old `config.json` is kept first as `config.backup-before-v<N>.json` beside it, and the message says where. Nothing is saved before you click it.
- **Zoom in the Theme preview.** The preview now fits the whole screen without blowing it up past its real size (**Fit**, the default), with − / + and **100%** as in the screen editor; past the fit it scrolls.
- **The Palette picker lists the palettes the themes carry.** Next to the six built-in palettes and yours, the 30 palettes of the template themes (Terminal · Amber, Paper · Ink and the rest) are there to pick on their own, tagged *Theme*. The Made of row names them instead of *Custom*.

### Fixed

- **Panel widgets draw in the accent.** A panel's sparkline, gauge, bar, shape and title dot with no color of their own drew near-black (the sparkline's area filled black); they now take the accent a widget would: the look's, else the skin's, else the default.
- **DiskIO, Network throughput and Storage health draw their write / upload line from the accent** instead of a fixed violet, so it follows the theme, skin and palette. A color you set still wins.

## [1.3.0-beta.38] - 2026-10-29

### Added

- **Apply to other screens… in Switch theme.** With each screen owning its look, one action gives several screens the same theme: tick the screens (or Select all) and Apply. It follows the usual rules per screen (the first theme on a screen replaces its look, Keep my background is honored) and is one undo step. The command palette has **Apply theme to all screens: ‹name›**.

### Fixed

- **Switching theme on a screen saved before 1.3.0-beta.37 now applies the theme.** Such a screen had no record of the last theme, so every value it held counted as yours and stayed: Paper · Ink left a black screen with see-through cards. The first theme picked on a screen, page or All screens with no record now replaces its look, as Reset does (a theme without a background leaves yours). Later picks keep what you changed since, as before.

### Changed

- **Each screen owns its look; All screens is gone.** The theme, corners, background, page font, fine-tune and
  performance (frame-rate cap, animations and the rendering switches) are set per screen, in Theme and in
  **Screens › Performance**. Settings › Dashboard keeps what is app-wide: the clock, seconds, date locale, cursor,
  page dots and kiosk refresh. Your screens look as before: the studio copies the old shared look onto each screen
  the first time it opens. That save moves the config to version 16; the server first keeps the old file as
  `config.backup-before-v16.json` beside `config.json`. An older beta can't save over a version 16 config, so to go
  back, restore that backup.
- **A theme brings its background unless you tick Keep my background.** *Include background* in Switch theme is now **Keep my background**, off by default. The command palette's commands are **Apply theme: ‹name›** and **Apply theme, keep background: ‹name›**.
- **The toast after a theme pick counts the widgets that keep their own look** where the theme sets one, with **Make them follow** (one undo step).

## [1.3.0-beta.37] - 2026-10-28

### Changed

- **Applying a theme adds to your look.** A saved theme or a template's look now sets the palette, skin and corners, and replaces only the style values the last theme set. Values you changed since are kept. Before, it replaced the level's whole widget style. On a page it sets the skin and style values; the palette, corners and background stay the screen's.
- **The background comes with a theme only when you tick Include background.** The command palette's *Apply theme* no longer adds one where none was set.
- **A template variant applied in Theme matches a new screen made from it.** Smoke, Tint and Float now set their card opacity, and variants swap their colors in the widgets, at a screen or a page. Switching to another theme takes that back; widget values you changed since stay.
- **Update ‹name› updates everywhere the theme is used.** Each screen or page that last applied it gets the new version and keeps what it changed since. *Save as Theme* makes that level use the new theme.
- **Theme shows the live look of a level.** The header reads *Live look of* with **All screens**, the screen and the page side by side (each with a menu for another screen or page). The left column starts with a theme card: the theme's name and where else it's used (or **Custom look** · not saved), a **⋯** menu with **Reset to ‹name›**, Rename, Duplicate and Delete, and what it's made of: **Palette**, **Skin**, **Corners** (a slider in px, shown in rem) and **Background**, each opening its own picker. **Switch theme** replaces *Start from* and *Apply a theme here…*. When you change a part after applying a theme, a bar offers **Update ‹name›** (naming the other places that change) or **Save as new**.
- **Fine-tune sections, renamed and regrouped.** Colors, Text, Shape & spacing, Surface & border, Units & format, Thresholds, Motion and Custom CSS, one open at a time, each with a one-line summary. The background, the corners and the skin moved to the theme card. A page lists every section; **Change here** makes one its own. Colors lists all 19 color tokens under More.
- **Chips say Changed here, From theme, From ‹screen›, Built-in and Locked.** *Set here* and *Custom here* are now **Changed here**, in Theme and in a widget's Style tab, and a value the applied theme set says **From theme**.
- **Apply theme from the command palette at the level Theme is set to**, with **Apply theme with background** as a second command.
- **Theme's preview shows what differs.** Pick any page of the screen above the preview to look at it; the level you edit stays. Widgets that don't follow the level carry a blue tag with the section they change, which **N widgets differ · hide tags** hides. Click a widget to see what it uses of its own, with **Use theme's value** and **Open in Edit ↗**; with none selected, **Make all follow**. Colors and card opacity a template variant set in a widget count as the theme's, not as a difference. The *Exceptions* list is gone: a screen's or page's own sections show as **Changed here** in fine-tune.
- **Theme's messages show above the preview** with **Undo**, and **Reset to ‹name›** after a theme applied with fine-tune kept.
- **One Library.** Themes, palettes and skins are no longer in the Library; a row at the end of its sidebar, **Themes, palettes and skins are in Theme →**, opens Theme. Saved Styles stay in the Library, where you can rename, duplicate and delete them.
- **Island looks moved into the island settings.** The six looks are buttons at the top of **Look** in Alerts & Island › Island and apply to the screen you are editing in one undo step. **Glass** is now **Frosted pill**, **Paper** is **Light pill** and **Theme card** is **Match theme**.
- **Widget Styles renamed.** *Default* is **Follow theme**, *Dark* **Matte dark**, *Light* **Matte light**, *Vivid* **Frosted** and *Mono* **Monochrome**. The surface material *Theme* is now **Match theme**.
- **A screen's Theme row in the page settings names its theme like the theme card:** the theme, **Changed from ‹name›**, **‹name› (deleted)** or **Custom look**.
- **The default skin is called Default everywhere.** The widget Skin setting listed *Auto* and *Default* as two choices; it now has one, **Default**, and every skin picker sets the same value. Skins are spelled the same everywhere: **TUI**, **HUD**. Nothing changes on screens you already have.
- **Words.** The New screen and New InfoPanel profile color chips are called **Variant**, and a variant is always named with its template (*Terminal · Amber*). An InfoPanel profile's *Palette* is **Profile colors**. The setting dots say **Changed here**, and a section's link to take it over says **Change here**. The command palette's *Theme › Typography* is **Theme › Text**, and the island's Color option *Theme* is **Match theme**.
- **US spelling across the studio:** color and customize in labels, hints and messages, in the gauge and InfoPanel editors too.
- **Help for the new Theme view.** Themes, Layouts and presets, Library, Widget settings, Quick start, the Glossary and the island help describe the theme card, Switch theme, the pickers, fine-tune, the preview and where Styles and island looks now live.

### Added

- **Saved palettes.** **+ Save current colors as a palette** in Theme › Palette keeps the 19 colors under **Yours**, after the six built-ins. Each has **⋯** with who uses it, Rename, Duplicate and Delete, and the theme card's Palette row names it when the colors match.
- **Switch theme.** Filter All, Saved, Templates or Light. Your saved themes say where they're used and have Rename, Duplicate and Delete; each screen template is one row with its variants as chips (Meters, Orbit and Ticker, which look the same, are one row). **Include background** is off until you tick it and stays as you left it until the studio closes. The toast says what changed and how many fine-tune changes were kept, with **Reset to ‹name›**.
- **Save to Library on a screen's page.** Select widgets, items, elements or groups, in any mix, and choose **Save to Library** in the layer menu or a group's inspector, or press `Ctrl+Shift+S`. It goes to the Library's Components with the same name dialog as on an InfoPanel profile. Parts keep their places relative to each other, widgets their settings, look and any name you gave them, groups their names and what they hold, and hidden parts stay hidden; only the files they use go with them. Dragged back onto a screen's page, it lands as a group with its widgets on the nearest free cells, or isn't added when a widget has no room. In an InfoPanel profile its widgets stay Studio widgets. It replaces the greyed-out *Coming soon* row.

### Fixed

- **Duplicating a built-in palette in the Library makes a palette.** It made a saved theme with an empty widget style; now it's a palette named "‹name› copy" under Theme › Palette › Yours.
- **A skin applied to a page from the Library shows.** Library › Skins › Apply to… › This page stored the skin on the page but left the page following its screen, so nothing changed. The page now uses its own skin, as when you customize the section in Theme. A section its screen locks stays the screen's.
- **An item placed freely keeps its shape.** An InfoPanel item or element you sized or moved with `Alt` on a screen's page no longer jumps to whole cells, and changes shape, the next time you drag it without `Alt`. Its corner snaps to a cell and a resize snaps only the edge you drag, so you can fine-tune it. **Snap to grid** in its inspector still puts it on the cells.
- **The studio window no longer stays black after WebView2 crashes.** When WebView2's browser process exits, the studio window is rebuilt and shown again (at most once a minute), instead of staying black until the app restarts. Hiding it to the tray and opening it again didn't help before.

## [1.3.0-beta.36] - 2026-10-27

### Changed

- **Every upload is in My library.** Images and videos uploaded before the Library, or straight into a background or an image widget, are added to My library when you open it, each keeping its file. The "uploaded files aren't in My library" banner and its Review window are gone.
- **Not used** replaces Unused, and now counts a file shown as a background or in a widget as used. In Not used, **Remove these files…** removes the images, videos and SVGs listed, after a confirm; a file a screen uses always stays.
- **Skins and templates no longer drag.** They had nothing to drop on; use their buttons.
- **A used file can't be removed.** Removing an image, video or SVG that a screen still shows keeps it and says why.
- **Edit's title bar and page tabs.** The title bar shows the screen, its size and the page, then a tag: **Imported from InfoPanel** or **Screen** (it was in the InfoPanel canvas toolbar). The page tabs show each page's icon instead of a Grid or Free icon, and end with **Made for** and then the **Export check** pill on every page, a Free page's too, or "Studio panels only · no export check".
- **The kiosk chip moved to the status bar.** "Kiosks show Main · rotation paused" sits next to the kiosk count and opens Live; the page tabs now hold only the tabs, **Made for** and the Export check. The settings button in the title bar is gone: **Screen settings…** is in the screen name's list. **Export check** is in the command palette (Ctrl+K) on a screen made for InfoPanel.
- **Every part gets an Export check mark.** On a screen made for InfoPanel, every part on the canvas carries its status in its top-right corner, the parts that export as is included, and grid widgets now have marks too. Esc now closes a grid page's Export check.
- **Page settings and a new inspector, with no Grid or Free.** Click an empty part of the canvas, or choose **Page settings** in a tab's menu, for **Page · {name}**: **Snap items to grid** with the `Alt` hint, then Name, Size, Columns × rows, Gap, Theme and Rotation (on an imported profile: Name, Size, Columns × rows, Background, Palette, Fonts and **Remap sensors**). Changing Columns × rows reflows what sits on the cells and keeps items placed freely where they are; a grid a widget wouldn't fit in is refused with a message naming it (up to three, then "and 15 more"). The Layout switch, the tab menu's Layout and the Grid → Free dialog are gone. A selected part's inspector starts with its name, **Studio widget**, **InfoPanel item** or **Element**, and where it sits: **PLACE ON GRID** with its cells, or **POSITION AND SIZE (PX)** with **Placed freely** and **Snap to grid**; type a value and press Enter. The tabs, **LAYER** and **On InfoPanel** follow.
- **No separate InfoPanel editor.** An .infopanel file imported onto a screen's page lands as a group of its items on the page, not as a canvas zone with Edit items and Done. On an imported profile there is no strip above the canvas any more: Show modes, Sensors, Compare and Save to Library are in the page's settings under **Preview**, and the zoom bar's **Studio | InfoPanel** replaces Draw all as; Undo, Redo and the layer commands are in the title bar, Layers and the inspector. **Layouts** on an imported profile says "Layouts add Studio panel areas. Imported profiles keep InfoPanel's layout."
- **Edit's last rough edges.** A Studio widget on an imported profile's page now shows in Edit before its data arrives, as on a grid page, instead of an empty box. "Data API not reachable" no longer pops up over the title bar; the status bar already says so. A hidden widget or item isn't drawn in Edit any more, as in Preview and the kiosk: its row in Layers is dimmed, and selected from there the canvas shows a dashed outline where it sits. An item's inspector drops the Position section (the place row above the tabs has X, Y, W and H; rotation, flip, scale and corner radius are in the Item section), a widget's inspector no longer has a **Visible** switch (hide and show it with its eye in Layers or `Ctrl+H`), an imported profile's pages show their own icon (a page by default), an untouched imported item reads "Unchanged from the imported profile.", and Add's category chips scroll sideways with a fade at the edge. Edit no longer says "zone": a zone is a widget, a blank zone a blank space, and **Small zones** is **Small sizes** (saved screens are unchanged). **Save to Library** for a selection on a screen's page is listed, greyed out, as *Coming soon*.
- **The InfoPanel view shows the export.** On a screen made for InfoPanel too, the zoom bar's **InfoPanel** now draws a page the way the export makes it and InfoPanel shows it: a widget set to Recreate is a picture with its live values on top, a Snapshot is a picture, a clock is InfoPanel's clock, and a widget left out isn't there. The Export check marks stay on.
- **Recreate exports a picture with live items on top.** A widget exported with **Recreate** is now a picture of the widget with InfoPanel's Gauge and Sensor items on top for its live values (a Sensor gauge's ring and number included). Screens you exported before will export differently; an imported profile you haven't edited still exports exactly as before.
- **Messages no longer cover the title bar.** The short messages after an action (Copied, Undo, a refused move) appear in Edit at the top centre of the canvas, under the page tabs, and elsewhere at the bottom of the window, above the status bar. Add's category chips also drag sideways now, and fade at the left edge once scrolled.
- **One kind of page, ready for the one editor.** Your screens are updated once when this version opens them. A Free page on a Studio screen becomes a normal page: its widgets go back on their cells and its InfoPanel items stay at the same pixels, in a group named after the page. A free area becomes a group of its items, at the same pixels. An InfoPanel profile, imported or made with New InfoPanel profile, keeps every item where it is and gets a grid of about 100 px cells. Nothing is removed; a page whose content hasn't loaded is left as it is. Older versions can't save over the updated screens.

### Added

- **Move InfoPanel items on a grid page, with Alt to place them freely.** Items and elements on a grid page can be selected, dragged and resized on the canvas. They snap to the cells; hold `Alt` to put one at the exact pixel, on top of a widget if you like, with a hint, a readout of its box and its start shown while you drag. Widgets stay on their cells and never land on another widget. Arrows move a cell, `Alt`+Arrows nudge an item 1 px, and `Ctrl+]`, `Ctrl+[`, `Ctrl+G`, `Ctrl+L`, `Ctrl+H`, `Ctrl+D` and Del work on the selection. On an imported profile the canvas shows its cells, items snap to them, and a Studio widget dropped from Add or dragged goes on free cells.
- **One Layers tree for every page.** Layers lists a page's widgets, InfoPanel items, elements and groups together, the top one first, on a screen's page and on an InfoPanel profile alike. Each row has its icon, name and kind, a move mark for an item placed freely, its Export check status, a lock and an eye. Drag rows to reorder them or into a group, double-click or `F2` to rename (a widget keeps its new name), and right-click for the layer menu: front, forward, backward, back, group, ungroup, move to group, snap to grid, lock, hide, rename, duplicate and delete, also on `Ctrl+]`, `Ctrl+[` (with `Shift`: to the front and back), `Ctrl+G`, `Ctrl+L` and `Ctrl+H`. The inspector has a **Layer** section with the order buttons and the group a part is in.
- **Groups that mix widgets and items.** `Shift` or `Ctrl` click selects widgets and items together. A selected group shows one box on the canvas with its name; drag it to move the group, by whole cells when it holds a widget ("Not enough room to move the group." when a widget would land on another). The Group inspector shows what it holds and its box, with **Select contents** and **Ungroup**. Exported to InfoPanel, a page's groups become InfoPanel Groups with the same parts, and the Export check says which Group each part goes in.
- **Add is a tile grid with a details card.** Widgets, InfoPanel items and elements are tiles, three to a row, with the widget's size and, on a screen made for InfoPanel, its Export check status. **Show** picks All, Widgets or InfoPanel items (items first on a screen made for InfoPanel), and **Recently used** keeps the last four things you added of any kind. Rest on a tile, or reach it with the arrow keys, for a card with a preview, a description, the size and what it becomes on InfoPanel. Adding something on a screen made for InfoPanel shows what it becomes on export, with **Undo** and **Change**. **Layouts** is greyed out on an imported profile.
- **InfoPanel items go straight onto a screen's page.** Adding an item or element from Add puts it on the page, on the cells (with `Alt` on the drop, to the pixel), into the selected group, and selects it; it no longer makes a free area. An item that reads a sensor asks for it next.
- **Click selects the group, right-click works on widgets.** On the canvas, a click on a part in a group selects the outermost group and a double-click selects the part. Right-clicking a widget opens the layer menu, with the widget's own commands below it.
- **See the page as it exports.** On a screen made for InfoPanel too, the zoom bar has **Studio | InfoPanel**. **InfoPanel** draws the page as the export will: items as InfoPanel draws them, the parts left out hidden. It changes only the view.
- **Edit from the keyboard.** `/` opens Add from anywhere in Edit with the search ready. In Layers, `Tab` reaches the selected row, the arrows move between rows, `Shift`+arrows select as they go, `Enter` or `Space` selects and `Ctrl+Space` adds or removes.
- **Empty pages and missing widgets.** An empty page says **Drop widgets or InfoPanel items here** with **Add** and **Import .infopanel**, and **Use sample layout** as a quieter link under them. A widget this version doesn't have shows as a grey "Widget not available in this version" box and is kept. A widget dropped where there are no free cells says "No free cells here."
- **A screen's InfoPanel items export.** Converting a screen to an InfoPanel profile now takes the items and elements on its pages (a page that was Free, a former free area) as the items they are, at their place and in their order, and the Export check lists them.
- **Letter spacing on InfoPanel text.** Text, Value, Clock and Calendar items have **Letter spacing** under Text. Studio panels show it; on a screen made for InfoPanel the field and the item are marked approximated, because InfoPanel shows the text without it.
- **A note when a newer beta exists.** On the Stable channel, Settings › Updates shows the newest beta's version when it is newer than yours and than Stable's own, with **Switch to Beta and check**. Stable still never downloads a beta.
- **Widget QA and the InfoPanel lab, in debug mode only.** With debug mode on and the server restarted, the server serves Widget QA at `/widget-qa` and the InfoPanel lab at `/lab/`, and Settings › Diagnostics links both to your browser. With it off the server answers 404 for both. The lab is a separate build (`dist/lab/`, about 1.4 MB, 0.25 MB compressed) that the studio and kiosk never load; in the app it works on the `.infopanel` files you open, without the corpus, installed-profile list, gauge library or font proxy of `npm run lab`.
- **The Library has everything.** New collections for **Skins** and **Screen templates**, and the built-in panels and the screen templates' looks sit beside your own panels and Themes, tagged **Built-in**. A skin applies to All screens, a screen or a page, and duplicates into a Theme of your own. A screen template's **New screen from this** opens the New screen page on it. Saved panels can be renamed, duplicated and deleted in the Library, and a built-in panel duplicated into one of your own.

- **More in the Library.** **InfoPanel templates**, **Island looks** and the **Built-in fonts** are listed, tagged **Built-in**. An InfoPanel template opens the New InfoPanel profile page on it, and an Island look applies to this screen or to all screens. A screen template has **Duplicate**: it adds a screen made from the template to Screens at once.
- **Delete several items at once.** **Select** (or Ctrl and Shift click) ticks cards; **Delete…** asks once and says what stays: built-ins, and files a screen uses.

### Fixed

- **Images, videos and SVGs couldn't be removed** from the Library: the check treated the item's own file as in use. Now only a file the screen config names stays.
- **`?widget-qa&settings=` opened the Settings window** instead of the QA page.
- **Locked widgets stay put.** A widget locked in Layers can no longer be dragged or resized on the canvas.
- **A text item's box shows what exports.** Selecting a text item placed freely shows its stored height in the inspector, not the height of the line it draws.
- **Library copies of a component on a page.** A component added onto a page from the Library now shows and jumps to its group.

## [1.3.0-beta.35] - 2026-10-27

### Changed

- **One editor for screens and InfoPanel profiles.** Design is now **Edit**, and it edits both: a grid screen, or an InfoPanel profile on its free canvas, with the same rail, Layers and Add tabs, page tabs and inspector. The InfoPanel item on the rail is gone. InfoPanel profiles are in **Screens** with an **InfoPanel** tag, and the filter is **All**, **Studio** and **InfoPanel**. **Import .infopanel** is in the Screens toolbar. Links that opened the InfoPanel view now open Screens on that filter. Undo covers grid and canvas edits in one history.
- **Renaming an InfoPanel screen renames its profile** in the same step.

### Added

- **The Export check.** On a screen made for InfoPanel, a button in the toolbar counts the parts that export as is, are approximated, become a picture or are left out, and updates as you edit. It opens a list in place of the inspector, where a click selects the part. Layers, the canvas and the inspector mark the parts and the settings InfoPanel can't draw, such as a card's background blur or a sparkline's end dot. The Export window lists the same check.
- **Studio widgets on InfoPanel profiles.** On a profile's page, **Add** lists the Studio widgets above InfoPanel's items, with **Show** (All, Widgets, InfoPanel items) and one search. A widget goes anywhere on the canvas, moves, resizes, groups and locks like an item, and draws live in the kiosk. Its inspector has **Place** (X, Y, width, height in px) and **On InfoPanel**: **Recreate** (InfoPanel items in one Group), **Snapshot** (a picture) or **Leave out**. The Export check counts each by that choice.
- **Grid or Free, per page.** Any page can switch between **Grid** (widgets snap to cells) and **Free** (widgets and InfoPanel items at any pixel) from **Layout** in the page settings or the page tab's menu, and each tab shows which it is. Grid → Free keeps every widget where it was drawn. Free → Grid snaps widgets to the nearest cells and keeps InfoPanel items and overlapping widgets together in one canvas zone, after asking. Switching back gives the page you started from, and each switch is one undo step. A screen can mix both kinds of page in its rotation.
- **Made for.** A screen says whether it is for **Studio panels** or **InfoPanel too**, from a button at the right of the page strip. Only a screen made for InfoPanel shows the Export check, the export marks and the **On InfoPanel** lines. Grid pages get the check too, with **Review conversion…**, and a grid widget's On InfoPanel choice is where the conversion starts.
- **InfoPanel items on grid pages.** Dragging an InfoPanel item or element from Add onto an empty cell makes a canvas zone there with the item in it; dropped on a canvas zone, it goes into that zone.
- **Free pages follow their screen.** Resizing a screen resizes its Free pages and keeps every item in place, with **Scale contents** in the message to scale them instead. Resizing the profile in the editor resizes the screen.
- **Config version 14.** A page that is one full-size InfoPanel canvas is marked a free page, and a profile whose pages are all free is marked as made for InfoPanel. The server refuses a save from an older version (13 or below) over a version 14 config, so an old tab can't drop the new fields.

## [1.3.0-beta.34] - 2026-10-26

### Changed

- **A new first-run setup.** It fills the window and has five steps: Welcome, Data checks, Your screen, Start and Finish. The data checks start as soon as it opens and test each link from InfoPanel to your screens in order: InfoPanel installed, running, a build with the Data API, the Data API turned on and answering, sensors found, readings that change, and Studio's own server. A check that fails or warns opens with numbered steps that use InfoPanel's own setting names, and some have a button: **Start InfoPanel**, **Restart InfoPanel**, or **Use** the address InfoPanel's settings name. Nothing blocks you: **Continue without live data** carries on. **Another PC** checks a Data API on another machine.
- **Your screen and Start match the New page.** The 17 size presets in their four shapes, this window's size or a size you type, then a template from the top picks for that shape (drawn with your readings), an InfoPanel profile, a blank grid, or **Browse all**, which opens the New page at that size.

### Added

- **Your kiosk address with a QR code** in the setup, to open your dashboard on a tablet or phone. **Copy** and **Open in browser** sit beside it.
- **Run setup in Settings › General.** Run again keeps your screens and saves nothing until you finish. Help's **Run setup again** opens it too.
- **Help on installing and updating InfoPanel and on a Data API on another PC**, in Sensors and the Data API.

## [1.3.0-beta.33] - 2026-10-26

### Changed

- **The Changelog page lists the last 10 releases.** It ends with a link to all releases on GitHub, and **Releases on GitHub** in the Settings sidebar opens the same page in your browser. Settings search finds both.
- **A new README.** It starts with what the app does and a screenshot, then lists the features, the install steps, the requirements and the limitations.
- **The InfoPanel home works like Screens.** It has the same title, toolbar (search, Show, sort, Import, New), cards and menus. Continue editing leads, then the profiles on your screens, then the ones saved in your Library. A profile card's menu adds Rename, Duplicate, Save to Library and Delete, each one undo step; Delete asks first and takes the screen too only when the profile is all that is on it. **New** opens the New InfoPanel profile page, which replaces the gallery the home used to show.
- **Help checked against the app.** Every article was read against the current menus and labels. The Quick start walks through the New page, the rail lists the InfoPanel view, the inspector breakpoints are 960 and 600 px, Add widget's tabs and the Default tags on Screens are named as they appear, and the follow-theme chips use their current wording.

## [1.3.0-beta.32] - 2026-10-26

### Changed

- **New screen and New InfoPanel profile are one page.** The templates sit on the left and a panel on the right shows the one you picked: a preview fitted to its shape (a tall one beside the fields), the size, the colours, the sensors and the name. **Create** works at any point, Enter makes it, and a double-click makes a card at the size it shows. **Screen** and **InfoPanel profile** at the top switch what the page makes, and the rail follows. On a narrow window it falls back to two steps, **Pick** and **Adjust**.
- **The gallery shows every shape at once.** It opens on **All**, one section per shape with the shape of your size first, so strip and tall templates are in view without a click. The chips say how many templates fit each shape, and **A–Z** lists them by name. Blank, the sample layout, an InfoPanel profile and Import sit in a row above the templates that stays in view.
- **Sizes are grouped by shape.** **Size** has a row each for Standard, Wide, Strip and Tall, a star on the template's own size, the panel a size is in its tooltip, and a width and height you can always type into. It says whether the size follows the template or was set by you, with a way back. A template at a shape it isn't made for gets a note that says how its zones are squeezed.
- **Sensors fold into one line.** The panel says how many of a template's sensors this PC has; an InfoPanel profile's line opens onto a row per sensor to fix one before **Create**.
- **A new InfoPanel profile is named after its template** until you type a name, as a new screen already was.

### Added

- **Search, colours and sensor counts on the cards.** Search finds a template by name, description, the widgets it uses and the sensors it reads (`fps` finds the frame-rate templates). Each card shows its colours as dots you can click, and how many of its sensors are found on this PC (`?` when the Data API can't be reached).
- **Recently used.** The last three templates you made something from lead the gallery, separately for screens and InfoPanel profiles.

## [1.3.0-beta.31] - 2026-10-26

### Changed

- **Widgets grow with large zones.** A widget in a large zone used to keep the size of its largest layout and leave most of the card empty. Now its text, numbers and graphs grow with the zone, up to two and a half times, and a zone's **Size (%)** applies on top. **This changes how existing screens look:** their large zones now show bigger content. Small and medium zones look as before.
- **Readings fit their box.** The Sensor widget fits its number to the box as a value, and sizes a gauge's number from the ring, so it fills a large tile and no longer spills out of a small one. A figure's "%" stays inside its zone, a console line keeps readable text, and a small ring drops its inside label instead of drawing it tiny.
- **Status Bar text follows the bar's height.** The text was never larger than 22 px. Now it follows the bar's height, and when the items don't fit it shrinks before any is dropped, so Meters, Orbit and Ticker show every reading at every size. Their pill sits in the middle of the screen at the height its readings fit. Meters on a wide screen stacks a pill each for the CPU, the GPU and the frame rate, and Orbit fills a wide screen.
- **Small fixes for short and tall zones.** The clock's time grows with its zone and its date and seconds grow with it. The OSD strip puts each label beside its value in a short row, the System widget puts CPU and RAM on one line, the process list shows only whole rows, and Now playing sizes its cover from the zone and gives the title two lines.

### Added

- **Every template look is a theme.** **Theme › Start from › From templates** lists the look of each screen template, and of each of its palettes (Graphite · Amber, Neon · Toxic, Frost Bar · Smoke and so on), grouped by template. Press one to apply it to any screen, or the copy button to keep it in Library › Themes and edit it like your own. A new screen made from a template looks exactly as before.

## [1.3.0-beta.30] - 2026-10-26

### Changed

- **New screen is a page, in two steps.** **New** on Screens opens a page in place of the cards instead of a menu and a popup. First **Start from**: Blank, the templates with their shape chips, and the sample layout, an InfoPanel profile or an import. Then **Size and look**: the size, the template's colours and a name beside a live preview at that size. **New InfoPanel profile** works the same way, and the InfoPanel home's Create cards open it on the second step.
- **Templates come at the size they are made for.** A template used to be made at the studio window's size, so an untouched New screen came out as large as the desktop. Now each template brings its own size (Meters at 1600 × 300, Deck at 1920 × 1080, in both New pages), until you change the size yourself. Blank starts at 1024 × 600, or the edited screen's size when that is a panel preset, and the first-run setup starts on the Panel size. Five sizes join the presets: 1920 × 440, 1280 × 400, 480 × 800, 600 × 1024 and 1080 × 1920.
- **Every template has a size of its own, and fits it.** Each screen template now names the size it is made for. The sizes of the text and readings inside it follow the screen's size from there, from 60 % to 160 %, so Cores, Tower and Quota no longer overflow on a small panel or look tiny on a large one. Gaming's top strip is tall enough to read on every size, Paper, Glass and Graphite have a wide arrangement of their own, Meters and Ticker fill the height of a strip, Cores' header labels are shorter, Deck's graphs are shorter on 1920 × 1080, Terminal shows three taller lines a pane on a strip, Streaming's wide arrangement uses the card player, and Console and Frost Bar have fewer cells on a standard screen.

### Added

- **Right-click menus on Screens and the InfoPanel home.** A right-click on a screen card, a saved Library card or an InfoPanel profile card opens the same actions as its **⋯** menu. Saved cards and the home's profile cards now have a **⋯** menu too, and a screen card's menu starts with **Open**.

## [1.3.0-beta.29] - 2026-10-26

### Changed

- **Smaller kiosk download.** A kiosk screen now downloads only the widgets it shows. Each widget loads on its own, all of a page's at once as soon as the screen is known; the screen's other pages follow while the kiosk is idle, and a kiosk changing screens keeps the old one up until the new one's widgets are in, so switching draws at once. What a kiosk loads before it can draw drops from 342 KB to 248 KB gzipped (27 % less), and the studio's from 657 KB to 564 KB; the first paint comes about 30 ms sooner on a fast PC. The studio loads a widget the first time it shows one, on the canvas or in the Add list.
- **Imported InfoPanel profiles open and edit more faithfully.** Text drawn without InfoPanel's font answers now takes the weight of its style (a "Bold" or "SemiBold" style drew regular before), a font InfoPanel can't answer for draws by its name instead of Segoe UI, and a styled font that isn't installed draws Segoe UI regular, as InfoPanel does. Sensors of a plugin renamed in a later version are found by reading id and name. The Sensors step has **Leave N unresolved unbound**, so a profile from another PC no longer takes three clicks per missing sensor. The Import door has **From InfoPanel on this PC…** for the profiles InfoPanel has installed here. An item kept as InfoPanel because its picture is missing names the file; the door no longer says "Imported 0 files" when it hands an `.infopanel` to the import steps. The editor's Add palette takes at most half the column, so Layers shows more than a few rows.

## [1.3.0-beta.28] - 2026-10-26

### Added

- **Palettes for the native InfoPanel templates, and closer copies.** Each of the 17 templates now has the palettes of its InfoPanel original (Graphite amber, teal and violet, Terminal green, amber and cyan, the Dark, White, Smoke and Float family, and so on). New screen shows them as a **Colours** row under the cards, the cards follow the pick, and the first-run template step has the same row. A reading a template asks for that this PC doesn't have is filled from a similar one or left out, and the zones next to it take its room, so Tower no longer leaves empty tiles. Terminal, Mono, Readout, Console and Deck are closer to their originals: Sensor Value has new **Line** (label, meter and value in one row) and **Figure** (a large light number) displays, the Clock a **Line** face, a size like 5,414 MB reads as 5.3 GB, and a custom CSS rule that starts with `:scope` now applies in the templates that used it (Paper's shadows, Mono's hairlines).
- **History and analysis widgets.** **Bottleneck Lens** names what holds a game back (CPU-bound, GPU-bound, VRAM full, thermal throttling, power limited or balanced) with the reason under it, and holds a verdict for a few seconds before it changes. **Frame Histogram** bins frame times over the last minute with the 1% and 0.1% lows and the 60 and 120 fps guides. **Session Stats** keeps min, average, max and time above a level for up to six sensors, with Reset in the studio. **Threshold Timeline** draws a green, amber and red lane per sensor over the last few minutes. They choose their sensors on drop and keep a short history in the page only: a reload starts it again. The kiosk entry grows by about 9 KB gzipped, and its budget with it.

- **Status bar presets: Meters, Orbit and Ticker.** The Status Bar widget has three new views, each its own entry in Add widget, drawn like the InfoPanel designs of the same names: Meters (double rings with rows of thin bars), Orbit (a load ring at each end, FPS in the middle) and Ticker (one line: CPU, GPU, FPS, time). They use new items you can put in any bar: CPU ring, GPU ring, CPU double ring, GPU double ring, FPS and CPU, GPU and FPS lines. The CPU and GPU are found by role. FPS shows a dash when no game runs, and the FPS line leaves itself out. In a narrow zone the bar drops the least important item first. Saved settings are unchanged.
- **Day Planner, Radial Clock Stack and On-Air Beacon widgets.** Day Planner puts today's calendar events on a time rail with a now line and a temperature and rain band behind them. Radial Clock Stack shows the day, the year or week, a sensor and the time to the next event as rings around the time. On-Air Beacon shows LIVE, REC or Off air from OBS, with the time it has been going. They refresh once a minute; only the live pulse animates. A sensor bound in a widget's settings is now streamed to the kiosk with the widget.
- **Native versions of the InfoPanel templates.** New screen lists 17 more templates under their own heading: Graphite, Glass, Neon, Paper, Mono, Terminal, Clock, Cores, Deck, Meters, Orbit, Tower, Ticker, Readout, Console, Frost Bar and Quota. Each copies the look of the InfoPanel template of the same name with real widgets, in the shapes the original fits, using the Status Bar's Meters, Orbit and Ticker views where the original is a pill. They come in their first palette only. The cards are now pictures of the template at the size, taken as they scroll into view; until one arrives it shows the plan of its zones. The Work template's Coding agents card no longer leaves a tall empty area on a tall screen. A Sensor Value ring no longer spills out of a zone that is taller than it is wide.
- **Screen templates.** **Screens › New › Dashboard from a template…** opens New screen: Blank or one of seven starters (General, Gaming, Work, Hardware, Streaming, Minimal, Status bar), sorted by shape with the same chips as New InfoPanel profile, and a size. Each template has its own arrangement for every shape it fits, brings its look (theme, background, skin and effects) as the screen's own, splits its grid to suit the size and finds this PC's sensors for the widgets that read one. A template that doesn't fit the chosen size switches to one it does. Creating the screen is one undo step. The first-run setup's Start from a template offers the same templates.
- **Align, distribute and multi-edit on the Design canvas.** Hold `Shift` and drag over empty grid to select every zone the box touches. With two or more zones selected, **Align and distribute** in the right-click menu and the command palette aligns them left, right, top or bottom (`Alt+A`, `Alt+D`, `Alt+W`, `Alt+S`), matches their width or height to the primary zone, and with three or more spaces them evenly (`Alt+Shift+H`, `Alt+Shift+V`). It works in grid cells; a change that would overlap a zone, leave the grid or go under a minimum size is refused and nothing moves. The inspector marks a setting **Mixed** where the selected zones differ. Each action is one undo step. Saved settings are unchanged.

### Changed

- **Converting to InfoPanel is experimental.** Convert zone and Convert screen say so in their menus and window. The conversion stays as it is; new widgets and effects are made for the dashboard's own screens.

## [1.3.0-beta.27] - 2026-10-25

### Changed

- **The startup screen is a setting.** "When the app opens" moved from the Screens page to **Settings › Dashboard › Startup screen**, where you pick Best fit for the window or one screen. A screen's **Shown on** panel links to it. The saved setting is the same one, so nothing changes for your displays.

### Added

- **Named displays.** A kiosk link can carry `?display=hall` (letters, digits, `-` and `_`, up to 32). Screens then lists each display with its online state, last seen time and address, and a picker that sets its screen from the studio, or leaves it following "When the app opens". Copy kiosk link takes an optional display name, and a screen's Shown on lists its displays. Links without a name work as before.
- **A screen and profile manager.** Screens is now one page for every screen and saved InfoPanel profile. Cards have thumbnails and a kind badge (Dashboard, InfoPanel, Mixed); search by name, kind or size, filter by kind, and sort by last edited, name, size or your own order (Move earlier, Move later). **New** makes a blank screen, a screen from the sample layout, or an InfoPanel profile or template. Rename, Duplicate, Export and **Copy kiosk link** are on each card's menu, and a panel shows whether the app opens on a screen and which kiosks show it now. Delete names what goes (pages, zones, InfoPanel canvases, the launch screen, kiosks) and an **Undo** in the message brings the screen back, canvases included; the last screen can't be deleted. Saved InfoPanel profiles from My library are listed too, to place, duplicate, rename or remove. The InfoPanel home uses the same cards and links to **Manage all screens**. Everything the old Screens page had is still there. Each screen now remembers when it was last edited.
- **Components, reusable pieces for both editors.** In the InfoPanel editor, **Save as component** (`Ctrl+Shift+S`, the toolbar or the Layers menu) keeps a selection, group or element in My library's new **Components** collection, with the files and palette colours it uses and the role of each sensor. Drag one onto a screen to get a canvas zone, or into an InfoPanel profile to merge its items where you drop it, as one undo step. Files are merged once, palette colours take the profile's, and sensors the PC doesn't have are matched by role, then Remap. A placed component counts as a copy, and My library won't remove a file a placed copy still uses. Components don't show as profiles. Saved settings and the profile format are unchanged.
- **Convert dashboard widgets to InfoPanel.** Right-click a zone and choose **Convert zone to InfoPanel…**, or use the command palette's **Convert screen to InfoPanel profile…**. Each widget is rebuilt from InfoPanel's own items (Recreate), pictured as it is now (Static snapshot) or left out, and your choice is kept on the zone. Panel widgets become Values, Bars, Gauges, Graphs, Tables, Text, Images, Clocks and Shapes; every other widget keeps its look as a picture of itself with its values taken out, and each value goes on top as a bound InfoPanel item in the same place, font, size and colour (bars as Bars, rings and level meters as Gauges, sparklines as Graphs, the time and date as a Clock and Calendar). Widgets that aren't made of InfoPanel data (Coding Agents, Countdown, Timer, Web Page, WaveLink) are named and left out. A widget whose values can't be read from the page yet is rebuilt from the readings it shows (hardware by role, plugins by their entries) on a card; one whose readings aren't on the PC goes as a snapshot. A zone becomes an InfoPanel canvas zone and is saved to the Library as a component, a screen a new profile (Screens › card menu › **Convert to InfoPanel profile**, or the command palette), and a report lists what each widget became. The page background is one picture under everything, a canvas zone keeps its items, and what else moves (a weather animation, a tile's colour) stays as it was when converted. Saved settings stay at version 13.
- **Your own icons, including one for each drive.** An Icon element in the InfoPanel editor can show an image or SVG from My library (or one you upload there) instead of a built-in icon, and a Drives element has a row for each drive to pick its own image or an icon from the set. The Drive Space widget has a **Drive icons** setting that does the same. In an `.infopanel` export your file is a plain Image of the profile's file (Native); My library won't remove a file a profile or screen still uses. A file is drawn as it is (an SVG isn't tinted) and fitted inside the icon box, keeping its shape. No brand or game emblems are included. Saved settings stay at version 13.
- **HWiNFO sensors grouped by device.** The Data page, the widget pickers and the InfoPanel editor's sensor list now show HWiNFO's sensors under the device HWiNFO reports ("CPU [#0]: ...", "S.M.A.R.T.: ...", "GPU [#0]: ..."). This needs an InfoPanel build that lists HWiNFO's devices in the Data API; with an older build HWiNFO stays one flat list.
- **Glowing numbers, in both editors.** Style › Typography has **Number glow** (Auto keeps the skin's own glow, Off removes it, Soft and Strong set one) and a glow color, for the theme, a page, a zone or one widget, following the usual theme levels. In the InfoPanel editor a Text or Value's Glow section now holds the radius and the colour together, and Row, Rows and Double ring have a **Value glow** switch. It exports as InfoPanel's own Glow settings. Readout and Console each have a glow colour set (Glow, Ice glow) with glowing numbers.
- **Ring faces, in both editors.** A ring can have a **Face**: a dark disc inside it with a Hex, Dots, Grid or Carbon pattern. The Gauges editor has it as a part (Decor, arc only), so a Custom gauge on the dashboard can have one, and the Ring and Double ring elements in the InfoPanel editor have a Face section. It's drawn once under the arc, so the moving arc never redraws it. InfoPanel can't draw a pattern, so the export bakes it into the ring's frames. Console's CPU and GPU rings now sit on a hex face.
- **Glass blur on Cards.** A Card in the InfoPanel editor has a **Background blur**, drawn live over whatever is behind it. InfoPanel can't blur an item's background, so the export bakes the blurred background (the profile colour and the images, shapes and cards under the card) into the card's image, and the card is badged Approximated. Text, values and gauges behind it stay sharp in InfoPanel. Frost Bar's cards now really blur the wash behind them.
- **A newer config version.** Saved settings are now version 13. A copy of the studio from before this release can no longer save over them (the server refuses it and asks it to reload), so it can't strip the glow settings.
- **An InfoPanel home page.** The rail's InfoPanel button now always opens it, even with a profile open. It leads with Continue editing, then Create (Blank and the templates, as cards that open New InfoPanel profile on that choice), then the profiles in this dashboard and in your Library as cards with live thumbnails, with Open, and Duplicate and Remove for the Library's. The editor's toolbar has a Profiles button back to it; the profile stays open.
- **Group management in the InfoPanel editor.** `Ctrl+G` groups the selection, from different groups too, and `Ctrl+Shift+G` ungroups; the Layers menu has both, plus Rename, Duplicate and Delete. Layers rows drag to reorder, into a group or out of one, several at once, with an indicator for above, inside and below, and a line saying why when a drop isn't allowed. Groups open and close (InfoPanel's IsExpanded) and rename in place. A click on the canvas selects a whole group; `Alt`+click or a double-click selects the item inside. Items keep their canvas positions through every move. A Cores element's bars stay managed by the element.
- **More elements in the InfoPanel editor.** Add now has Row, Rows, Graph stack, Dual graph, Double ring, Drives and Shadow text. A Row is a label with its value on the right, an optional icon and a thin bar; Rows lists several, evenly spaced. Graph stack puts 2 to 4 labelled graphs in rows, and Dual graph draws two series over each other. Double ring is two rings, each on its own sensor, with a value in the middle. Drives makes a tile per drive from the Data API. Shadow text puts a dark copy behind a Text or Value. The Help article says what each exports as.
- **Five more profile templates: Deck, Meters, Orbit, Tower and Ticker.** Deck is a second-screen dashboard of cards, Meters a wide pill with double rings and rows with thin bars, Orbit a pill with a ring at each end, Tower a tall card of readings with graphs, and Ticker one long line of text. Each comes in Dark, White, Smoke and Float (no cards, shadowed text), and Deck also in Tint. They are built from the editor's own items and elements, so you can edit every part. New Profile now offers 1920 × 720, 1600 × 300, 1280 × 160, 1080 × 240 and 480 × 1920, and picks the size a template is made for. FPS needs InfoPanel's RTSS plugin; without it those rows stay unbound for Remap.
- **Histogram and fill opacity on Sparkline.** A Sparkline can draw bars, which export as InfoPanel's histogram graph, and its fill has an opacity.
- **Colours by value on Ring and LED bar.** Each colour takes over from a percent of the range, so a ring turns amber and red as it fills.
- **Rounded gradient look on Bar.** One button sets half-height corners and a gradient fill.
- **Four more InfoPanel templates: Readout, Console, Frost Bar and Quota.** Readout is three instrument panels with one huge number each. Console is a header strip, CPU and GPU rings, RAM and VRAM bars and a tile for each drive. Frost Bar is frosted glass cards over a soft wash. Quota is a large clock with a CPU, RAM, GPU and Disk list. Each has two or three colour sets, and New InfoPanel profile has 1920 × 540 and 1920 × 720 sizes. Memory speed is a new sensor role.
- **New sensor roles for templates:** FPS, 1% and 0.1% low, frame time, VRAM used, total and temperature, GPU memory clock, hot spot, fan and voltage, RAM total and free, disk free, busiest CPU core, CCD1 and CCD2 temperatures, 12V rail and UPS power.

### Fixed

- **Sensor roles and drives found in HWiNFO.** GPU hot spot, memory speed, GPU fan, memory temperature, CCD temperatures and FPS are found in HWiNFO when LibreHardwareMonitor has no such reading, and HWiNFO's temperatures no longer show "Â°C". The Drives element finds HWiNFO's drives as they are really reported, named from the device list when the Data API sends one.

## [1.3.0-beta.26] - 2026-10-25

### Added

- **A sensor dropdown in the InfoPanel editor.** An item's Sensor section now opens a searchable list of the Data API's sensors, grouped by source and device, with each sensor's live value. It works from the keyboard, binds the item natively, and replaces the Choose sensor button. The raw bindings (sensor type, HWiNFO ids, Libre and plugin ids) are shown read-only under Binding details; Sensor name is still editable there, and Value type is still a choice list.
- **Sensors at Create.** New InfoPanel profile lists every sensor the chosen template reads, with the one found on your PC, in the same dropdown. Change any of them, or leave one unbound, before you press Create.
- **InfoPanel profiles in the Library.** The Library's Canvases are now InfoPanel profiles, drawn on their cards. Edit profile opens the InfoPanel editor. The editor's toolbar has Save to Library, which becomes Update in Library once the profile has an item. The InfoPanel page lists the saved profiles that aren't on a screen under In your Library, and New InfoPanel profile can start from one and, with Also save to Library, keep the new profile there too.

### Changed

- **The Clock template counts seconds.** Its ring now reads InfoPanel's clock plugin (Clock · Second) over 0 to 59 and is baked with 60 frames, one for each second, instead of showing CPU load. The CPU label and value under the date are gone. Without the clock plugin the ring is left unbound and Remap lists it.

## [1.3.0-beta.25] - 2026-10-25

### Added

- **The Export window says what the other PC needs.** For an .infopanel it lists the fonts the profile uses that Windows doesn't ship, and which sensor sources it reads: HWiNFO sensors are matched by name when InfoPanel imports, Libre and plugin sensors must exist there with the same ids.
- **Profile templates.** New InfoPanel profile now starts from Blank or one of eight templates: Graphite, Glass, Neon, Paper, Mono, Terminal, Clock and Cores, each with three sets of colours and a live preview at the size you pick. A template lays itself out for any size, binds to your PC's CPU, GPU, RAM, disk, network and uptime sensors, and leaves anything it can't find unbound, named in a line over the canvas with a Remap button. It's built from the editor's own items and elements, takes its colours from the profile's palette, and exports like any profile.

### Changed

- **Profile.xml now matches what InfoPanel's own export writes.** The same elements in InfoPanel's order, empty text as `<X />`, and the window state of the PC it came from (active, topmost, window position, process triggers) left at a fresh profile's values, so an imported profile doesn't arrive inactive or pinned. Item elements and empty groups and gauges follow InfoPanel's order too, checked against real profiles.

### Fixed

- **Image and gauge-frame URLs InfoPanel would ignore.** InfoPanel only keeps an HTTP address that starts with http:// or https:// and an RTSP address that starts with rtsp:// or rtsps://; the editor now refuses others instead of exporting them.

## [1.3.0-beta.24] - 2026-10-25

### Added

- **Elements in the InfoPanel editor.** A new Elements group in Add: Ring (a value arc with a gradient, end dot, ticks, LED segments or a glow), LED bar, Card (rounded, with a gradient, stroke, drop shadow or glow), Glow, Divider, Icon (a searchable set of icons), Cores (one bar per CPU core, bound to its load) and Sparkline. They draw live in the editor and on kiosks, and export as InfoPanel items: what InfoPanel can draw goes as its own items, the rest is baked into images or gauge frames when you export.
- **Export badges.** Layers and the inspector mark each element Native, Baked or Approximated, with the reason. The Export window bakes everything that needs it, with progress, and lists what an approximation loses.
- **A palette for each InfoPanel profile.** Accent 1 to 3, text, sub-text, track, card, warning and critical, in the profile settings. New items and elements take these colours, and changing one recolours everything that uses it. The palette stays in the studio; the .infopanel file carries plain colours.

## [1.3.0-beta.23] - 2026-10-24

### Added

- **The InfoPanel editor, on its own page.** InfoPanel on the rail opens it: the Add palette and Layers on the left, the canvas in the middle, the inspector on the right. It edits a canvas zone, with undo and redo in the studio's history; Edit items on a canvas zone opens it there, and with nothing open the page lists the dashboard's InfoPanel profiles.
- **New InfoPanel profile.** A profile from scratch, with a name and a size (480 × 320 up to 1920 × 1080, or custom), as a new screen in the editor. It's on the InfoPanel page, in Design's Add list under Layouts, in the Import window, in the Library and in the command palette.
- **Add palette for InfoPanel's 14 item kinds**, grouped as Text, Data, Media and Layout. Each new item gets InfoPanel's own defaults and goes where InfoPanel would put it: into the selected group unless it's locked, else on top.
- **Profile settings.** With nothing selected the inspector edits the profile: name, size, background, font, colours, font scale, Show FPS, OpenGL and the web view settings, with InfoPanel's own checks. Resizing keeps every item in place.
- **Snapping and guides in the InfoPanel editor.** A move or resize snaps to the canvas's edges and centre and to the other items, with guide lines; hold Alt to stop it. Shift keeps a drag on one axis and a resize in proportion. The selection shows its size, and a hint line under the canvas names the keys.
- **Several items at once.** With more than one item selected, the inspector aligns them (left, centre, right, top, middle, bottom), spreads them evenly across or down, and edits the fields they share, such as X, Y, font and colours. Each is one undo step.
- **Drag from Add.** Drag a kind from the Add palette onto the canvas to create it there; a click still adds it centred.
- **New items look at home on the profile.** Text takes the profile's colour; Bar, Graph and Donut sit on a muted track with a blue accent and no frame; a Gauge is a blue ring; a Shape is a rounded card a little lighter than the background. They're ordinary InfoPanel fields, so the .infopanel file carries them.
- **A bound Table takes its plugin's column format**, when the InfoPanel build reports it.
- **Locked items let clicks through on the canvas**, to the item below. Select them in Layers.
- **Sensor picker with native bindings.** Choose a live Data API sensor, by source and device; the item gets InfoPanel's own binding, so the .infopanel file reads that sensor. On an InfoPanel build that reports no sensor ids it binds the preview only, and says so.

### Fixed

- **A remapped sensor was lost in the .infopanel export.** A Remap choice, in the editor or at import, now rewrites the item's InfoPanel binding too.
- **The .infopanel export now writes `_valueType` next to `ValueType`**, as InfoPanel's own files do.
- **Reset to automatic in Remap now restores the original sensor.** After a choice it used to resolve the new binding, so only undo brought the old one back.
- **The Remap panel keeps its selected row after a choice.** It used to jump back to the first row.
- **Audio Meter's Auto said it picks the loudest device.** It meters the default device: the default output, or the default input when Show is Inputs. The Device list's Auto row now says so and names the device it follows right now.

## [1.3.0-beta.22] - 2026-10-24

### Changed

- **Every release is built from code that passed its checks.** The release build now stops unless the tagged commit passed CI (or the nightly run), and it runs the desktop app's Rust tests before building the installer.

## [1.3.0-beta.21] - 2026-10-24

### Added

- **Pick audio devices, inputs and outputs, in every audio widget.** Audio Meter, Meter Bridge, Volume Mixer, Visualizer, Now Playing's visualizer and Wave Link have a device list you can tick several from, and **Show** (All devices, Outputs or Inputs) narrows it. The Visualizer draws the loudest of the devices you pick. Wave Link's Inputs are its channels and input devices, its Outputs the mixes. Inputs need InfoPanel.AudioMeter 1.5.0; with an older plugin every device counts as an output. A saved single device carries over as one picked device.

### Fixed

- **Audio Meter's Volume bar and mute marker never showed for the default device.** One device meters the default device unless you pick another, and its volume and mute weren't found; they now come from the volume plugin's default device. Meter Bridge's default-device column gets them too.

## [1.3.0-beta.20] - 2026-10-24

### Changed

- **Help covers the newer settings.** Startup explains where the studio opens, Release the hidden studio, Reduce studio animation when unfocused and Refresh the Studio; The studio explains Design preview data and the Frozen chip; Diagnostics lists Open WebView2 task manager; Kiosk explains Allow editing from other devices. App zoom is described correctly: it scales the studio and the app window.

## [1.3.0-beta.19] - 2026-10-24

### Removed

- **The bundled Node.** The app no longer ships `node.exe`, so the installer and the installed app are about 80 MB smaller. The dashboard server runs inside the app, as it has since beta.18.
- **The Server setting** (Settings › Diagnostics). It chose between Node and the app's own server; there is only the app's own server now, and a stored Node choice is dropped when the app starts. `npm start` and `start-dashboard.bat` now run the same server from source and need Rust (stable) installed.
- **"Stop it and start the app's server"** when another server holds the port. A server you run yourself from source (`npm start`) is used as it is; anything else on the port gets the usual choices (use the next free port, view logs).

### Fixed

- **Updates leave no old files behind.** Installing over an earlier version now clears the bundled Node folder and the app's old web files first, which an update used to keep (about 90 MB on an install that started before this release).

## [1.3.0-beta.18] - 2026-10-24

### Changed

- **The native dashboard server is now the default.** The app runs the dashboard server itself instead of a separate Node process: about half the memory (41 MB against 82 MB), less idle CPU and one process fewer. Existing installs move over on their next start. If something misbehaves, Settings › Diagnostics › Server › Node switches back, and please report it: Node is going away in a later release.

## [1.3.0-beta.17] - 2026-10-24

### Added

- **A native dashboard server (experimental).** Settings › Diagnostics › Server (experimental) › Native runs the dashboard server inside the app instead of as a separate Node process. The server answers the same, reads and writes the same files, so you can switch back and forth. It uses about half the memory: 41 MB against 82 MB for the app plus the Node server, idle or with five kiosks connected. Node stays the default for now.
- **Design preview data.** The Design canvas can show a snapshot of the sensor values instead of live data: *Frozen*, or *Frozen when unfocused* (now the default: live while you work, frozen a minute after the Studio loses focus). A frozen Studio stops its own Data API stream and its effects, using a fraction of the CPU. The zoom bar shows "Frozen · HH:MM" with Refresh (Shift+F) and Go live for this session; F toggles it. Kiosks, Kiosk view and the Data view stay live. Settings › Studio, or Settings › General › Window.
- **Open the studio in Microsoft Edge or your browser.** Settings › General › Window › Open the studio in: the app window (default), Microsoft Edge in app mode, or the default browser. The app then runs no studio window of its own; with Edge already open this saves most of the studio's memory. The tray, a second launch and Settings' links open it there, and asks before opening a second one. In a browser the Studio saves as soon as its tab is hidden, asks before closing with an unsaved change, opens Kiosk view in a window of its own, and opens Help in a tab.

### Changed

- **Coding agent hooks start about eight times faster.** The Claude Code and Codex hooks now run a small native helper (`ips-agent.exe`) instead of Node: about 6 ms per event instead of 50. The app moves existing hooks over on its next start; nothing to do.
- **The Design preview setting follows you between the app window and a browser studio**, and a browser studio picks up Dashboard and Studio settings changed in the app's Settings window.
- **The hidden Studio gives back its memory.** After 10 minutes in the tray its page is closed (Settings › General › Window › Release the hidden studio: 1 minute, 10 minutes, an hour or never); opening it from the tray rebuilds it in a moment. Edits are saved before it closes; unsaved undo history is lost.
- **The kiosk page downloads about 200 KB less script.** Gauge icons come from markup made at build time, so the page no longer carries React's server renderer.
- **Kiosks and the Studio draw fewer frames when nothing moves.** Clocks wake only when the time they show changes, finished animations stop asking for frames, and the animation loop sleeps until something is due: a page with only a clock, weather or visualisers runs at about 35 frames a second instead of 60, and at none with nothing animating.
- **The Studio slows down in the background.** A minute after its window loses focus the canvas moves at 5 frames a second and weather, visualisers and other effects pause; they resume the moment you come back. Turn it off in Settings › General › Window › Reduce studio animation when unfocused.

### Fixed

- **Calendar events on the 31st (or 29 February) kept repeating only until the first month without that day.** They now skip such a month and carry on.
- **The font list cache and the coding agents' settings files are written atomically**, so a crash can no longer leave a cut file.
- **A kiosk no longer starts on its local copy of the layout.** Until the server's config arrived it showed the local copy (the defaults in a fresh browser), reported that profile (`main`) as shown, and its widgets connected to that copy's Data API address. It now waits for the server's config (or for the server to be unreachable) before it draws.

## [1.3.0-beta.16] - 2026-10-23

### Fixed

- **Frame Pacing and the FPS widget's frame-time graph** no longer jitter or bend into odd shapes:
  - a slow frame now rises, as on RivaTuner's own graph;
  - the scale moves in round steps and ignores a game's loading spikes, which used to flatten the line, and the line is drawn straight between readings;
  - a frame time RivaTuner reports that doesn't fit the frame rate (0.1 ms at 130 fps) is replaced by the frame rate's average;
  - the budget lines are on the graph's own scale and read as "60 fps · 16.7 ms", with their labels beside the graph;
  - the time axis says 2 min, the span of 120 one-a-second readings;
  - the FPS graph cuts menu and loading-screen spikes.

## [1.3.0-beta.15] - 2026-10-23

### Changed

- **Less CPU and GPU on the kiosk.** Measured on a 1920×550 strip with 11 widgets, about 0.94 → 0.7 of a core at 60 fps, with nothing turned off:
  - a widget's blur is skipped over a solid page background, where it shows nothing (images and videos keep it; the island and alerts always do);
  - weather effects, the art drift behind games, visualizers and animated Meteocons draw at most 30 frames a second, even when Max FPS is higher (meters and values keep Max FPS);
  - animated Meteocons follow Max FPS and stop while hidden: they used to animate at the display's rate;
  - a smoothly scrolling graph redraws once its line has moved half a pixel instead of every frame;
  - a Blur of 0 no longer keeps a blur layer.
- **Cheaper animations, same look.** The island's critical glow pulses an overlay's opacity instead of a box-shadow, the retro header's cursor blinks in steps, and gauges, meter markers and the playtime bar no longer transition `all` or layout properties (the playtime bar's segments now change size without gliding).
- `tools/perf/render-bench.cjs` measures a page's CPU and memory with one kind of drawing switched off at a time.

### Added

- **Refresh the Studio** (Settings › General › Window): the desktop Studio reloads itself after saving, to give back the memory a long session holds (an overnight run grew it to 2 GB). When idle for 30 minutes (default), daily at 04:00, or off; only while its window isn't focused.
- **Rendering options** (Settings › Dashboard › Performance): Ring glides, Limit blur (on by default, caps widget blur at 12 px), Blur inside widgets and Live graph glow. Rings step, inner blurs are off and graph glow is a static copy of the line unless you turn them on.
- **Refresh kiosk pages** (Settings › Dashboard › Performance): kiosk pages reload once a day at about 04:00 (default; each kiosk adds a few random minutes), or never.
- **The desktop Studio uses less memory while it isn't focused** (WebView2's low memory target), **reloads itself if its page crashes or hangs** (at most once a minute), and **says when WebView2 has updated** and a restart would pick it up.

### Fixed

- **Edit canvas in the Library** opens the canvas editor. For an imported canvas not used on any screen yet, it showed the import dialog again; it now adds the canvas as a new screen and opens it. Double-click a canvas card to do the same.

## [1.3.0-beta.14] - 2026-10-23

### Fixed

- **The Studio window no longer scrolls.** With the Add panel open, the whole window could scroll down and cut off its top: the list's hidden labels stretched it.
- **Live previews for every view.** Hovering a view in the Add panel (Weather · Glance, System Overview · Graphs, …) showed nothing: it now previews the widget in that view.
- **Options only where they work.** System Overview's Graphs and Gauges, Weather's Forecast, Glance and Week, Drive Space's Segments and Bars and Bluetooth without batteries no longer list options that change nothing there. `npm run audit:views` lists the options a view shows but never uses.
- **Monochrome Meteocons icons.** The Weather widget's monochrome icons showed as a solid square in the installed app; they now draw in the text colour.

## [1.3.0-beta.13] - 2026-10-22

### Added
- **Status Bar widget.** A one-row bar with a left, a centre and a right slot, each holding any of the logo or your
  own text, date, time, weather, CPU / GPU / memory, temperatures, download / upload, disk, network, volume, battery,
  now playing and uptime; an item with no data is left out. Three views, each its own entry in the Add panel: Edge,
  Pill and Islands. It leaves a gap at the page centre for the Dynamic Island, with the centre items split around it,
  and drops items from the outer ends when the bar is narrow.
- **Weather: animated backgrounds.** An opt-in rain, snow, hail, thunder, fog, cloud, wind, sun, or moon and stars
  effect behind every Weather view, based on [web-weather](https://github.com/greywen/web-weather) by greywen (MIT).
  Settings: Intensity, Particles, Speed, Wind, Lightning, Clouds and fog, Strength, and Show to preview a condition.
  It uses more CPU, GPU and memory on the kiosk, follows Max FPS and stops with reduced motion. There is no sound.
- **Weather: Glance and Week views, and Meteocons icons.** Glance is a big icon with the temperature, condition and
  place; Week lists Today and the next days, each with an icon, high and low. Weather and Forecast can now draw
  [Meteocons](https://github.com/basmilius/meteocons) (MIT) in Fill, Flat, Line or Monochrome instead of the app
  icons, picked from the provider's icon code before the description, with optional animation. Animated icons use
  more CPU and memory on the kiosk, and run outside the Max FPS cap. App icons stay the default.
- **Coding Agents: Summary and Limits views.** Two more layouts, each its own entry in the Add panel: Summary lists the
  plan limits with their reset times, today's tokens and the sessions with a short status; Limits is the limit bars
  alone, larger. Per-model weekly limits and the Claude Code version show when the statusline reports them.
- **Countdown widget.** Counts down to an event, or up from it: pick a date (and optionally a time), an event name,
  whether to count until, since or automatically, and a breakdown of days, years or live seconds. Three views, each its
  own entry in the Add panel: Inline, Tiles and Big number. Settings gain native date and time pickers.
- **Drive Space: Segments and Bars views.** Two more layouts, each its own entry in the Add panel: one row per drive
  with its icon, name, used / total and a segmented or slim fill bar that turns warn and critical past the
  thresholds. The List view is unchanged.
- **System Overview: Graphs and Gauges views.** Two more layouts, each its own entry in the Add panel: Graphs draws a
  sparkline row per metric, Gauges open-arc dials. Both follow the chosen sections and colours; pick which drive (and
  whether it shows activity, used space or read + write) and which network adapter (down, up or both, with an optional
  top speed in Mbps) they read.
- **Widget views in the Add panel.** Widgets with several layouts list each as its own entry (Weather · Forecast,
  Game Spotlight · Ticker, Now Playing · Vinyl, …), which adds the widget with that view already picked.

### Changed
- **Advanced switch in widget settings.** The inspector now hides what most people never touch: sections that follow
  the theme collapse to "Follows theme" with a Customise button, the "More" rows and the CSS & locks card stay
  out of the way, and one Advanced switch (also under Settings > Studio) shows everything inline.

### Fixed
- The FPS Monitor's and Frame Pacing's frame-time graphs read like an FPS graph: a drop or a stutter now dips
  instead of peaking, and Frame Pacing's refresh-rate lines sit where those frame rates fall.
- Starting the app, or opening the studio from the taskbar or tray, no longer flashes a white window before the
  studio appears.

## [1.3.0-beta.12] - 2026-10-22

### Changed
- Font lists (Theme's Page font and a widget's Font) show each font in its own typeface, so you can see it before
  picking it.

### Fixed
- The Settings window uses the Studio's thin scrollbar.
- Long dropdown lists, such as the font lists, scroll with the thin scrollbar instead of the Windows one with arrows.
- The terminal skin's braille graph no longer causes "ResizeObserver loop" errors in the app log, and that notice is
  logged as a warning now, since nothing fails.

## [1.3.0-beta.11] - 2026-10-22

### Added
- **A new Add panel** in Design (the tab is now called Add). Widgets, Panels and Layouts have their own tabs, and the
  widget categories sit in one scrolling row of chips. Each row shows the name, a one-line summary and the size it opens
  at. Hovering a row shows a live preview of the widget beside the panel, with its full description.
- Search matches names, summaries, categories and synonyms (`temp`, `vram`, `rtss`). Press `/` to search, ↑ ↓ to browse
  and Enter to add. When nothing matches, **Add a Sensor** is one click away.
- Adding a widget puts it in the first free spot, shrinking it to fit when there is less room. A toast says what was
  added, with **Undo**, and the new zone flashes. A **Recent** group lists the last three widgets added.
- Select a blank zone on the canvas to fill it: the widgets that fit it exactly are marked **Best fit**, the ones too
  big for it are dimmed, and a click fills the zone.
- While dragging, the drop outline snaps to the grid, shrinks to fit, covers a blank zone to fill it and turns red where
  there is no room.
- Settings › Studio › Editor has **Left panel width** (Narrow, Default or Wide, in place of the pixel slider; an old
  width moves to the nearest option), **Widget list** (Comfortable or Compact) and **Preview on hover**.

### Changed
- The Studio opens on **Screens**, now at the top of the rail. **Data** moved below Alerts & Island.
- Theme's **1 · Start from** collapses like the other sections.
- Dropdown lists open in the Studio's own menu style instead of the system list.
- The Settings and Help windows use the Studio's thin scrollbar, and open without a white flash.

## [1.3.0-beta.10] - 2026-10-22

### Added
- **Allow editing from other devices** is a new app setting, off by default, for a server on the local network. A
  server restart applies it.
- **Open WebView2 task manager** in Settings > Diagnostics shows memory and CPU for each WebView2 process (renderer, GPU
  and the rest).

### Changed
- **Editing from other devices is off by default.** A server on the local network lets other devices view the dashboard
  and kiosks, but only this computer can change the config and integrations; turn it on in Settings > Server. Stream
  Deck and kiosk control are unaffected, and a Studio opened elsewhere says why it can't save.
- **The Studio pages carry security headers**: a content security policy, no MIME sniffing, and no framing of the
  Studio and Settings pages by other sites. Kiosk pages stay embeddable.
- **The image proxy refuses private-network addresses**, including on redirects.
- **Developer tools are available in debug mode only**, and Diagnostics shows the button only then.
- **Live widgets use less CPU.** Bars, meters and markers animate on the compositor, colour cells and segments step with
  the data, rings glide for 300 ms with Smooth on and step otherwise, and the frame loop sleeps between capped frames.

### Fixed
- **A hidden or minimized studio no longer keeps rendering.** Its webview is suspended while the window is in the tray or
  minimized, and wakes when you open it, so it no longer spends CPU and memory on a window nobody sees.
- **Links in the studio open in the browser again.** They had been refused by the shell with a "not allowed by ACL" error.

## [1.3.0-beta.9] - 2026-10-22

### Changed
- **Settings is its own window again**, and it holds everything that isn't design: **App** (General, Server, Coding
  agents, Updates), **Dashboard** (frame rate and animations, clock and date, kiosk behaviour, Reset everything…),
  **Studio** (editor preferences), then Diagnostics, Logs, About and Changelog, with search over all of them. Open it
  from Settings on the rail, `Ctrl+,`, the command palette, the tray's Settings or Update…, or Help's "Open settings".
  In a browser it opens as a tab with Dashboard and Studio.
- **Dashboard settings apply at once.** There is no Save: each change is saved on the server, reaches the kiosks
  straight away and shows up in the Studio without touching your unsaved design edits. Dashboard lists every screen
  that uses its own frame rate or animations, with a link that opens it in Screens. Studio preferences changed there
  apply to the open Studio window as you change them.
- **Screens is on the rail**, after Theme, and a settings button beside the screen name in the title bar opens Screens
  on the screen you are editing (on a phone, Screens is under More).
- **A screen's own frame rate and animations are easy to find.** Settings › Dashboard lists the screens that override
  Frame-rate cap or Animations ("MyDefault uses 30 fps") with Reset and a link to the screen. Theme's Motion section
  says on which screens Smooth is off, and the Frame-rate cap hint says why: below 60 fps transitions are off and graphs
  step at the data rate.
- The Studio window can call only the desktop commands it uses (13, down from 39); the Settings window has its own
  set. If the server isn't running, Settings opens with the App pages only.

### Fixed
- Layers, the selection bar and the widget inspector show each widget's own icon instead of a plain box for all of
  them.

## [1.3.0-beta.8] - 2026-10-21

### Added
- **A new studio layout.** The rail is labelled and every item is a full view: **Design**, **Theme**, **Library**,
  **Gauges**, **Data**, **Alerts & Island**, **Help** and **Settings**. The title bar holds the screen and page switcher, the
  command palette, **Import**, **Export**, **Live** and **Save**, and a status bar shows the Data API (with its
  response time), the server, the kiosks, updates and whether your edits are saved.
- **Theme** is one editor for the look at every scope. Pick **All screens**, a screen or a page in the scope bar;
  the sections are Colors, Typography, Shape & spacing, Surface & effects, Border & glow, Background, Units & format,
  Thresholds, Motion and Advanced. **Lock** a section to force it on every page and widget of a screen, see every
  widget and page that does not follow in **Exceptions** (**Make it follow** puts one back), and **Apply a theme here…**
  or **Save as Theme** for a whole look. A screen can have its own page font.
- **Where a value comes from.** A chip on every inheritable section reads **From All screens**, **From Screen**,
  **From Page**, **Custom here**, **Locked** or **Built-in**. Its menu resets the section, jumps to where it is set,
  or makes a widget's look the theme for all screens, this screen or this page. Editing a section that follows turns it
  **Custom here**; there is no switch to flip.
- **Screens** is a view of its own (the switcher's **Manage screens…**): **When the app opens**, a card per screen,
  and a detail panel for size and fit, grid, rotation, performance and the page order.
- **Settings** has three tabs. **Dashboard** is what every screen shares (frame rate, clock and date, kiosk
  behaviour, **Reset everything…**), **Studio** is your editor preferences, and **App** is the desktop app's startup,
  server and update settings inside the studio. The tray's **Settings** and **Update…** open **Settings › App**.
- **Data** has a Connection card (status, Data API URL, **Test connection**) above the source tree, and a point table
  with a display name per source and where each point is used.
- **Alerts & Island** has **Rules**, **Island**, **Defaults** and **History** tabs, with the Dynamic Island set per
  screen and the widgets that send to it listed. The Island tab's preview is the real island and follows every
  setting as you change it; **Preview an alert** plays in it.
- **A sensor alert can watch several sensors**, each with its own condition (CPU temperature over 95 or GPU
  temperature over 85). It fires when any one holds and names the sensors that fired; `{sensor}` is a new text token.
- **Themes and Styles in the Library** show their colors, shape and keys, where they're used, and **Apply**,
  **Rename**, **Duplicate** and **Delete**. **Edit in Theme** opens a saved theme in the Theme editor and
  **Update ‹name›** saves your changes back to it; the Style tab and the Library offer **Update ‹name›** for a saved
  Style the same way.
- Theme's **Start from** shows one **Current look** line (the saved theme it matches, or the palette and skin) over
  **Saved themes**, **Palettes** and **Skins**.
- Double-clicking a canvas in the Library opens the canvas editor (**Edit canvas**); one not yet on a page comes in
  as a new screen first.
- **One door in, one sheet out.** **Import** accepts a config backup, a screen, an `.infopanel` file, a gauge, a frame
  sequence, an image, a video or a font, from the button or dropped anywhere in the studio, and tells you what it
  found. **Export & back up** has **Save backup**, **Export this screen**, **Export a page for InfoPanel** and
  **Export a gauge**, each with **Copy JSON**. Replacing everything backs up first by default.
- **Live** controls the kiosks right now and never saves: show a page, pause rotation, dim, mute alerts for an hour,
  the Dynamic Island, **Reload all kiosks** and **Open kiosk view**. The page tabs show which page the kiosks are on.
- **Narrow windows and phones.** Under 1280 px the left panel starts closed. Under 960 px the rail is icons with
  tooltips, the inspector is a card you can drag by its header and close with Esc, and the status bar shows dots.
  Under 600 px the rail is a bottom bar (**Design**, **Theme**, **Library**, **More**) and the inspector a bottom
  sheet with big rows. Every view fits without sideways scrolling.
- **First-run setup.** With no saved config the studio opens a short setup: connect the Data API, pick your screen
  size, start from a template, an InfoPanel import or a blank screen, and name your first page with widgets found in
  your sensors. **Help › Run setup again** repeats it.
- **F1** in a focused Theme section opens how sections follow and lock. Text fields show a focus ring.
- The Library keeps its side menu and gains **Themes** and **Styles** collections beside Panels, Gauges, Media, Fonts
  and Canvases. Custom gauges show in the Library and open in **Gauges**.

### Changed
- **Screen** is the word for a profile, and **All screens** replaces All profiles, Global and General. **Panel**,
  **Theme** (a saved whole look), **Style** (one widget's look) and **Skin** have one meaning each.
- The profile inspector (Layout, Look, Behaviour) is gone: the **Page** inspector shows with nothing selected, and its
  contents live in Screens, Theme, Settings, Data and Alerts & Island. A link marked **↗** opens the one place a
  setting lives with its control focused.
- The widget **Style preset** menu is replaced by **Start from a Style**, **Save as Style** and **Make this the theme
  for…**. Widgets keep their looks.
- The kiosk page font, the Dynamic Island font and clock, and **Frame-rate cap** (was Max FPS) and **Animations**
  moved to their homes in Theme, Alerts & Island and Settings › Dashboard.
- Config version 10 drops the old zone `preset` key and changes nothing else. Version 11 stores a sensor alert's
  condition as a one-item list; rules behave as before.
- An app-notification alert is titled with the app's name, and its text is the notification's own title and message
  (the island's Notifications source too).
- Settings, Help and first-run speak of **the Studio** and **the desktop app** rather than "this browser" or "this
  PC". The page's **Live** row reads **Show on kiosks now** and says Save doesn't change it.

### Fixed
- A restore waits for the backup it takes first, and stops without replacing anything when the backup cannot be saved.
- Tray **Settings** opens **Settings › App** even when the studio window has only just been created.

### Removed
- The Profiles, Alerts and Island drawers, the **Follow** bars, **Pin for editing**, and the
  top bar's separate Import and Export menus, **Copy profile JSON** and **Kiosk view** buttons.

## [1.3.0-beta.7] - 2026-10-21

### Added
- Control actions for the Stream Deck plugin and other remotes:
  - **Mute alerts** for 1 to 1440 minutes with `POST /api/control/alert` `{ action: "mute", minutes }`, and `0` to unmute. Muted alerts still land in the history.
  - **Reload kiosk**, **dim the screen** and **show or hide the Dynamic Island** with `POST /api/control/kiosk` `{ action: "reload" | "dim" | "island", profile? }`.

  The control state carries `mutedUntil`, and each profile's `dim`, `island` and `reload`, so keys can show the current state. None of these touch `config.json`.
- Profiles: a card's **⋯** menu has **Duplicate**, **Always open this one** and **Export profile**, which saves one
  profile as a `.json` file. **Import** in the panel header adds a profile from such a file, or from Copy profile JSON.
- **When the app opens** at the bottom of the Profiles panel: **Best fit for the window** or **Always the same profile**.
  It replaces the Auto-pick toggle, and the setting it saves is unchanged. Tags on the cards show which profile opens:
  **Opens now** and **On launch**.
- The page strip shows **Cycling every N s** while page rotation is on.

### Changed
- With nothing selected, the inspector shows the profile's settings in three tabs: **Layout**, **Look** and
  **Behaviour**. It replaces Profile, Appearance and General.
  - **Layout** has the name, design size (with **Use this window's size**), Fill or Scroll, and a live grid preview
    with Columns and Rows steppers, Gap and Edge padding.
  - **Look** has Theme, Widget style and Background. Each has an **All profiles | This profile** switch, which
    replaces Inherit/Custom and the Apply-to scope. Corners follow the Theme switch. Widget style gets **Apply to
    every widget**, which locks every section of the profile's widget theme.
  - **Behaviour** has the page list with drag to reorder, Cycle through pages with interval presets, the Dynamic
    Island, Performance (with its own switch), Clock and date, Display, Studio and Connection. The General settings
    now live here in the studio.
  - Search and the Changed filter stay in the widget inspector only. In the desktop app, a footer link opens App
    settings.
  - Delete profile moved to the card's ⋯ menu, where it asks first.
- Clicking a profile card now only picks the profile to edit. It no longer changes which profile your displays show or
  turns auto-pick off. Pin for editing is gone, because a card click does what the pin did. The active card lists its
  pages and **Add page**. The top bar's profile menu lists profiles to edit.
- Left panels are at least 280 px wide.

## [1.3.0-beta.6] - 2026-10-21

### Added
- Max FPS and Motion under General › Performance, with a per-profile override under Profile › Performance and kiosk
  URL overrides `&fps=` (5, 15, 30, 60, 0 for unlimited), `&animations=0` and `&motion=reduce|full|system`. Max FPS
  defaults to 60, so nothing changes until it is lowered.

### Changed
- The kiosk no longer redraws at the display's rate when nothing changes. Animated gradients, smooth graphs and
  moving gauges share one frame clock capped at Max FPS, hidden items and gauges that reached their value cost
  nothing, and the Clock colon blinks once a second from the clock's own tick instead of a CSS animation. With
  Motion on Reduce they stay still. Motion also follows the URL and profile overrides.
- Scrolling text no longer uses a CSS animation. One Marquee, driven by the shared frame clock, scrolls InfoPanel
  items in both Faithful and Native mode (Faithful marquee text never scrolled before) and the new **Scroll when
  too long** option of the text widget. Clock widgets set to Time or Date take a .NET **Format**
  (`hh:mm:ss tt`, `dd/MM/yyyy`). Importing InfoPanel in native mode turns scrolling Text into the text widget with
  scroll on, and a Clock or Calendar keeps its Format, so "scrolling text" and "date and time format" no longer
  appear among the app work native mode asks for.
- Animated shape gradients turn without re-rendering the view: each frame only rewrites the gradient's own
  numbers, so a profile with animated gradients no longer rebuilds its whole scene (React commits drop from the
  frame rate to about one a second) and uses less CPU. The look is unchanged.
- Max FPS and Motion now reach the loops that still ran at the display's rate. Audio visualizers, the Ken Burns
  pan on game art and the pulsing dot of a working coding agent run on the shared frame clock, and with Motion on
  Reduce the visualizers hold one still frame and the pulse and pan stop. Below 60 fps, or with Reduce, widgets also
  drop their CSS transitions and animations (bar and ring glides, spinning icons, equalizer bars), which ran at the
  display's rate and re-laid out the page every frame; readings step at the data rate instead. At 60 fps and
  above nothing changes.

## [1.3.0-beta.5] - 2026-10-20

### Changed
- Profile previews are small screenshots instead of live renders, so they cost no running widgets. The Profiles
  panel is back to compact rows with a 104×60 thumbnail, and the top-bar profile menu shows a smaller one. The
  edited profile's screenshot is retaken from the canvas 2 seconds after you stop editing and when you save; the
  others are drawn in the background, one at a time, when the browser is idle. Imported InfoPanel profiles now
  preview as they look instead of a grey box. Screenshots are kept in this browser only, never in the config.

## [1.3.0-beta.4] - 2026-10-20

### Changed
- The Settings and Help windows show the studio logo in the title bar, and About shows it large. Settings ›
  Changelog lists each category's headlines with a "Show all" button, opens only the newest release, and no longer
  has a Markdown view.
- The Alerts and Dynamic Island panels on the left now look like the inspector on the right: the same collapsible
  sections, field rows, switches, selects and number boxes, with hints behind the info icon. Every setting does what
  it did before. The Dynamic Island groups (Shape, Idle, Look, Clock, Motion, Alerts, Dashboard notices) and the
  Alerts rule editor (Rule, the sensor or notification source, Display, Switch to page, Highlight widget) are sections.
- The Profiles panel shows each profile as a card with a live preview of its first page (its background, theme and
  widgets, drawn by the same renderer as the dashboard and scaled to fit), and the top bar's profile menu shows a smaller
  one, instead of a plain outline. A video background shows its poster. Previews are drawn only while on screen.

## [1.3.0-beta.3] - 2026-10-20

### Added
- The studio can pin a profile for editing: a pin in the Profiles panel, or "Pin this profile for editing" in the top
  bar's profile menu. While pinned, the studio keeps editing that profile and choosing a profile or Auto changes only
  what displays show ("Show on displays"); a new or imported profile is pinned and leaves the displays alone. The pin
  is kept in the studio's own storage, never in the config.
- Desktop app: Kiosk view resizes the window to the shown profile's exact size (even past the screen) and Back to
  studio restores the studio's size, position and maximized state. Moving the pointer to the top edge shows a strip with
  Back to studio, Minimize and Close. Kiosk view shows the profile the studio was editing and, in Auto, does not switch
  profile when the window is resized.

### Changed
- The studio's left rail is grouped with thin dividers: Profiles, Theme; Layers, Widgets; Gauges, Library; Alerts,
  Dynamic Island; Data sources. The Add button is now called Widgets.

## [1.3.0-beta.2] - 2026-10-20

### Added
- Gauge cards on the Gauges page have a right-click menu: Open in editor, Add to canvas, Duplicate and Export (disabled
  exactly when the detail pane disables them), and for gauges in My library Rename (in place on the card) and Delete
  from library. Delete on a focused library gauge card asks to delete it too.
- The Library's banner for uploaded files that are not in My library now has Review…: a list with a thumbnail, size and a
  "Used by a profile" tag per file, to add the ones you want to My library or delete the unused ones (after a confirm).
- Help: a "?" on the studio's left rail (above Keyboard shortcuts), a Help item in the tray and F1 open a Help window
  with 30 articles, search across Help and Settings, and links that open at a heading. F1 opens the article for what you
  are doing (the selected widget kind, the open drawer, import or remap). In a browser Help opens in a tab.
- Settings has a Help link in its sidebar footer, and its server error messages have a Learn more link to the matching
  troubleshooting section.

## [1.3.0-beta.1] - 2026-10-20

### Added
- A hand tool pans the studio canvas at any zoom: drag with the middle button, or hold Space and drag. The cursor
  shows a grab hand; Fit (and switching profile) puts the page back in the middle.
- Desktop app: the server can be stopped and started (tray and settings), and "Start the server on launch" can be turned
  off. While it is stopped or failed the window shows the start page with a Start button.
- Desktop app: server bind errors are recognised (port in use, with the first free port suggested; Windows blocking
  the port), and `GET /api/server/stats` reports uptime and connected clients without debug mode.
- Desktop app updates: a state machine (check, download with progress, cancel, install), a Stable | Beta channel and
  background download. Beta tags (`vX.Y.Z-beta.N`) publish as prereleases and feed the `updater-beta` release.
- Desktop app: new settings for app zoom, auto-restart after a crash and remembering window size; the settings file
  moves to version 2 (`host` becomes `listen`: local or lan) and keeps every existing value.
- Gauges in the Library are drawn from their spec (thumbnails and the detail preview) instead of a generic icon;
  image sequences still show their first frame.
- The gauge editor has "Save as new" next to Save when the gauge already has a library item: it creates "<name> copy"
  and later Saves update that copy (a profile gauge is linked to it instead of the original).
- The Library detail pane animates the selected gauge (a vector gauge sweeps its value, an image sequence plays its
  frames at its speed) and plays the selected video (muted, looped; the overlay button plays and pauses). Cards stay
  still, and reduced motion keeps the gauge still and stops the video autoplaying.
- Library cards have a right-click menu: the item's actions (Set as background, Open in editor, Duplicate, Export…),
  Rename and Remove from library. Delete on a focused card removes it too.
- The desktop app shows only its own right-click menus; the webview's menu (Back, Reload, Inspect) is gone, except in
  text fields, which keep cut, copy and paste.
- Desktop app: the settings window is redesigned as a sidebar of sections (General, Server, Coding agents, Updates,
  Diagnostics, Logs, About, Changelog) with search (Ctrl K). Every change saves at once; settings the server reads at
  start (port, who can connect, allowed host names, debug mode) show a restart bar with Undo and Restart server.
  It adds app zoom (Ctrl +, Ctrl - and Ctrl 0 in the window), server start, stop and error cards, a live log viewer
  for the server, app and studio, the update flow, an About page and the bundled changelog.
- The studio's left rail has a Settings button under Keyboard shortcuts (desktop app only).

### Changed
- The "Desktop app settings" item left the studio's ⋯ menu; the rail's Settings button opens the settings window.
- The studio top bar no longer has the Design | Sources switch: Sources opens and closes from its rail button, and
  the other rail items go back to the design view.
- Removing a library item asks first, and also deletes its file (a gauge's frames too) when no profile, canvas or
  other item still uses it. Copies already placed stay.
- A profile or dashboard background's image and video pickers list only My library's Backgrounds of that type; when
  there are none they say so and open the Library. A file uploaded from the picker is also added to My library (once,
  with its size, so a wide one is a Background). Typing a URL and dropping a library file still work.
- Library: "Add uploaded files to My library" appears when uploaded images or videos are not library items (older
  background uploads) and adds them as "Upload <id>"; files that belong to an imported canvas, a saved canvas or a
  gauge are left out.

### Fixed
- Save to library on a gauge in the profile (a Custom gauge widget or a canvas Gauge item) updates the library item it
  was placed from or first saved to, instead of creating another item each time; the editor header says "Saves to <item>".
  If that item was deleted, the next Save creates a new one. Known limit: a canvas gauge is linked by its item index
  path, so deleting or reordering canvas items can move a link to another gauge.

## [1.2.0] - 2026-10-20

### Added
- The `.canvas.zip` font licence review offers "Swap for <font>" for a font that may not be shared: same-category
  fonts from My library replace it in the exported package only, and the package carries the alternative's file (#41).
- Library › Fonts reads the licence column from the font file itself (name table, as declared: "OFL (declared)" or the
  declared text in a tooltip) for Data API and supplied fonts, not only those also in My library (#41).
- Import › Save has "Keep InfoPanel's screenshot for Compare" (off by default): the chosen screenshot is stored as an
  asset and the canvas remembers it, so Compare starts on it and "Change screenshot…" still picks another. The
  `.canvas.zip` carries neither the screenshot nor its id, and a screenshot whose file is gone falls back to choosing one (#43).

- Image-sequence gauges export from the Gauges page as `<name>.gauge-frames.zip` (PNG frames plus a `manifest.json`)
  and import back with "Import frames (.zip)", validated and capped like the other importers (#49).
- The Gauges page editor: an SVG template gauge has a Scale part (min, max, unit, decimals); a profile gauge's name is
  editable in the header and lands in the canvas item's Name or the widget's label; the filmstrip takes Left / Right
  to select, Shift+Left / Right to move and Delete / Backspace to remove frames, never while typing; and a library
  gauge shows "· My library" in the header (#48).
- Library › Profile assets: "Use for selection" sets a stored file as the picture of the selected image widgets (off,
  with the reason, when nothing selected shows an image), numbered frame series (three or more, `fan_000.png`, `fan_001.png`, ... without gaps) collapse
  into one row with a frame count that expands, and a "Tiled" badge and filter mark the file the page background tiles (#46 part B).
- Tests pin near-duplicate detection (a re-encode is caught; a resize is not, by the same-pixel-size rule) and a
  style preset dropped on a widget (#46 part B).
- A "Custom gauge" panel widget draws a gauge from the Gauges page inside a custom panel, with the same drawing as the
  Custom gauge zone widget; pick a preset in its Kind card, set its width, bind a sensor. Like the zone widget it is
  drawn live and has no `.infopanel` export (#47).
- Gauge cards on the Gauges page (presets, profile gauges and My library) drag to the canvas with the "Drag here to
  place it on the canvas" pill, and drop as a library gauge does (#47).
- "Add to canvas" for an image-sequence gauge offers the page's canvas zones and inserts the gauge into the one picked
  (#47).
- Widget settings v2, shared controls: a Thresholds control (zone bar, Warning / Critical sliders with an Off chip,
  Critical never below Warning, temperatures in °F when the widget reads °F), a device picker that states what Auto
  picks ("Busiest adapter · now Wi-Fi") with live readings and a checkbox list for multi-device rows, Small zones
  (Auto / Full / Card / Dense, Card only where the widget has a summary card) and Density in the Fit section, a 9-cell
  alignment with Spread (quick-bar-able), and Units & format rows (temperature unit, rate unit, decimals, clock)
  where the widget formats them. Thresholds, units and format, the meters' response and palette roles are themed.
- Thermals has "Use sensor limits" (on by default) instead of "0 = per sensor".
- Audio meter's amber and hot zones are an Audio level threshold (dB), defaulting to the old 72 % / 90 % of full scale.
- CPU monitor has Units & format (temperature unit and decimals of its temperatures).
- Widget settings v2 files all 54 widgets' rows by task (never under a shared "Content" group), with their colour rows on the
  theme palette:
  - The nine sample widgets (System overview, Now playing, Sensor group, Audio meter, Weather,
    CPU monitor, Uptime, Steam profile, Web page): their rows are filed by task as drawn in the concept, with per-section
    More rows. Their colour rows follow the theme palette (System overview CPU…Network = Series 1–6, Sensor group dots
    = Critical / Series 3 / Series 5, Audio meter level / hot = OK / Critical, Now playing visualiser colours = Series 1–3
    and Critical for the peak caps); look toggles (tints, cover background, heat ramps) stay per widget. Weather's view
    is a preset that sets its three toggles in place and reads Custom when they differ; Sensor group's Auto-discover is
    a Readings mode, and each listed sensor has a tune button for its own label, bar maximum, thresholds and decimals;
    Steam profile's Data tab shows whether the Steam API is connected; Uptime and Web page, which bind nothing, have a
    disabled Data tab.
  - The system and hardware widgets (Menu bar, KPI tiles, Status tracker, System status, Vitals,
    Service health, Process list, Core heatmap, GPU rings, GPU monitor, Memory usage, Thermals, Power draw, Fans): rows
    are filed by task. Sorting, history length, the fan spin and the menu bar's click behaviour are in Behaviour; bar
    scales and the Thermals / Fans full-scale values are in Data; the GPU rings and the Thermals fan dot follow the
    theme palette (Series 1 and 2, Series 3), the core heatmap ramp stays per widget. Status tracker's per-track levels
    are More rows of Thresholds.
  - The storage, network, info and audio widgets (Drive space, Storage health, Disk I/O, Network
    throughput, Network adapters, Clock, Timer, Coding agents, Calendar, Forecast, Sensor value, Custom gauge, Volume
    mixer, Meter bridge, Visualizer, Wave Link): rows are filed by task. Drive sort order, the Meter bridge peak hold and
    the Visualizer dynamics are in Behaviour; bar scales, the Meter bridge floor and the Wave Link meters are in Data;
    the Drive space neutral tint is a per-widget look toggle. Their colour rows follow the theme palette (Disk I/O read /
    write and Network download / upload = Series 1 and 2, the audio level colours = OK, hot / clip and muted = Critical,
    Visualizer colours = Series 1-3 and Critical for the peak caps). Custom gauge's gauge and frames data is no longer
    listed in the inspector.
  - The gaming and plugin-card widgets (FPS monitor, Game spotlight, OSD strip, Frame pacing,
    Playtime share, Steam friends, Steam game, Achievements, Steam library, Steam news, Text file, Notifications,
    Departures, Bluetooth, Stream Deck): rows are filed by task. FPS monitor's View and Bluetooth's View are presets that
    set their toggles (and read Custom once one is changed), the FPS target is in Data, Steam friends' sort order,
    Notifications' history length, Frame pacing's samples and Game spotlight's Ken Burns motion are in Behaviour, and the
    scrim darkness is a per-widget look row. Their colour rows follow the theme palette (FPS ring and sparkline = Series 1
    and 2, playtime slices = Series 1-6, friend statuses = Series 1 / OK / Warning / Critical / Series 2, Bluetooth
    battery = Warning and Critical).
- Widget settings v2, the theme editor (Studio › Theme in the rail, a page's Theme… in its menu, "Edit theme" on the
  canvas, the palette's "Theme editor…"): a scope list (All profiles, the profile theme, each page), live previews of
  CPU Monitor, Weather and Audio Meter under the edited values with Theme / Custom / Locked chips per section, "Who
  doesn't follow the theme" per section with Reset to theme (the widgets follow again and keep their own values), and
  the inspector without a Show tab: Style adds Status & series colors (Series 1-6, OK, Warning, Critical) after
  Colors, Data is Units & format (all four rows), Behaviour is Thresholds (every quantity) and Motion. The profile
  theme locks per section ("Default for all widgets · N custom on <page>", Lock / Unlock, and Lock all); a page follows the
  profile per section ("Follows the profile theme" + Customize, "Custom for <page>" + Use profile). The palette's
  "Go to setting" reaches every theme row (Accent, Glow, thresholds…) and opens the editor there; a widget's Follow
  bar link opens the theme it names (the page's or the profile's).
- A colour row that follows its palette role names the role ("Series 1") instead of "Auto".
- Widget settings v2 for panel widgets: a selected panel widget has the zone's four tabs (Show: Kind chips, Content,
  Size & placement; Style: Typography, Color, Custom CSS; Data: Bound data, Binding, Units & format; Behaviour:
  Thresholds, History, Fill), only the sections its kind reads, so a change of kind drops the rest. Typography,
  Color, Units & format and Thresholds follow the panel, which follows the theme ("Follows panel “Rig”" + Customize,
  "Custom for this item" + Use panel, Locked by the profile theme). New Thresholds for stat, value, bar and gauge:
  the bound sensor's unit picks the quantity (% load, ° temperature, else value) and the value or fill takes the
  palette's warning / critical colour. A widget that follows Thresholds is off until a theme level sets that
  quantity's levels. The Custom gauge kind chip shows only on a widget that already is one.

- A Gauge panel widget has its own Ring size (`size`), instead of sharing the font size row with text kinds, so changing
  its kind no longer carries the ring size over as a font size.

### Changed
- Widget inspector tabs are Show · Style · Data · Behaviour (was Content · Style · Data); a remembered Content tab
  opens Show, and a tab with nothing in it is dimmed and never picked by default. Sections follow the widget settings
  v2 spec: Header and Fit in Show; Skin & graphics, Colors, Widget colors, Surface, Typography, Size & spacing,
  Border & glow and Custom CSS in Style; Units & format in Data; Thresholds, Dynamic Island and Motion (Graph updates)
  in Behaviour. A widget's color groups and Style rows land in Widget colors (no longer hidden as advanced), its
  Thresholds group, GPU Monitor's temperatures, System Overview's Trends and the visualizer dynamics in Behaviour.
- "More (n)" at the end of a section replaces the Advanced settings switch and its "Show N advanced settings"
  button (also for the extra theme colors): open per section and widget type for the session; Search and Changed
  list More rows inline.
- Widgets declare whether they draw a header and what they draw in small zones. Clock and System Overview show only
  Title (a title draws their header); Calendar, Game Spotlight, KPI Tiles, Menu Bar, OSD Strip, Steam Game, Vitals
  and Web Page have no Header section: Title and Icon close Fit, and Show title is gone from all ten.
- The phone sheet's tiles use the new short labels (Header, Fit, Skin, Colors, Widget, Surface, Type, Spacing,
  Border, CSS, Format, Alerts, Motion, Island).
- Widgets follow a widget theme per section instead of the Follow global / Custom switch: each themed section (Skin &
  graphics, Colors, Surface, Typography, Size & spacing, Border & glow, Custom CSS, Motion) has a Theme / Custom /
  Locked pill and a bar ("Follows the profile theme · Desk" + Customize, "Custom for this widget" + Use theme).
  Following rows show the theme's values, read-only; Customize starts at them, or at the widget's own values kept
  from before; Use theme keeps those values stored. Editing a look row no longer flips the widget to Custom, the
  Changed count and section reset count only own values that apply, and a pinned quick-bar row of a following
  section shows the theme's value and opens its section. Copy style, Save style and Use as global style take the
  look the widget shows of its own; Paste style makes the sections it sets custom.
- The profile's style is its widget theme, over the all-profiles style; "Force global style" locks every section of
  the profile theme (All profiles: of every profile), and the old Inherit choice is gone. Pages can carry a theme of
  their own per section (no editor yet). The Global style tab no longer lists Dense summary, Summary card and Scale
  with the zone: they are per widget now. The island reads widgets' resolved settings.
- The Dashboard inspector has no Global style tab: its rows are the theme editor's All profiles and profile theme
  scopes. Appearance › Scope keeps "Apply to" for skins, presets, theme colours and surface and opens the theme
  editor. "Force global style" is gone: locking is per profile now (a profile theme locks its own sections, Lock /
  Unlock per section or Lock all), so the old All-profiles Force, which locked every profile at once, has no one-click
  equivalent; lock each profile instead. "Make all widgets follow" is Reset to theme per section in the editor. The
  palette's force toggle reads "Lock / Unlock every theme section" (this profile).
- A section the profile theme locks is the profile's on every page too: a page's own values for it stay stored but
  no longer apply (before, a custom page section still showed under the lock).
- Default thresholds now come from the theme, which shifts these unstored defaults: System status and CPU monitor
  load 75 / 90 → 80 / 92; Drive space (and its Dynamic Island source) 80 / 92 → 85 / 95; GPU monitor temperature
  75 / 85 → 80 / 90 °C; System overview VRAM warning 90 (critical at the load level 92) → 85 / 95; Meter bridge
  −18 / −6 dB → −9 / −2 dB; Status tracker tracks 1–2 50 / 80 → the load threshold 80 / 92. Stored levels are kept,
  and where only one level of a pair was stored the other keeps its old default. A Thermals widget with one level set
  (the other per sensor) gets the CPU sensor's old limit (80 / 90 °C) for the other.
- The stored config moves to version 9 over four steps (a build of an older version is refused saving over it), each
  keyed on the old keys and run on load:
  - Version 6: `styleMode` becomes per-section `follow` (Follow → every
    section follows; Custom or unset → the sections with own look values are custom), a profile's `style` and
    `styleEnforce` become `widgetTheme` values and locks (the dashboard's force switch locks the profiles without
    their own), and a global Dense summary, Summary card or Scale with the zone is written into the widgets that
    rendered with it. Nothing renders differently after the upgrade. Saved panels placed from the Library show their
    own look as custom sections; appearance presets keep themed keys only.

  - Version 7: renames the shared keys (`variant` + `compactView` → `compact`, `layout` → `sizeTier`, `alignX` /
    `alignY` → `align` + `alignSpread`, thresholds → `warn.<quantity>` / `crit.<quantity>`, device keys → `device` /
    `devices`, `units` → `tempUnit`, a Clock's `format` → `clock`) and drops the unused `autoScale`. Settings > General's
    12-hour clock moves to the theme's Clock format. Widgets that stored a value keep it as a custom section; an own
    value equal to the old widget default is dropped, so the widget follows the theme. A Clock set to the old explicit
    24-hour format is one of those: it now follows the clock format (General's 12-hour setting, else the theme).
  - Version 8: renames Now playing's visualiser keys (`waveformVariant` → `vizStyle`, `vizRamp` → `vizColor1`,
    `waveformSensitivity` → `vizGain`, `visualizerBarCount` → `vizBars`, `visualizerAlign` → `vizAlign`,
    `visualizerOrientation` → `vizOrientation`, `visualizerMinLevel` → `vizMinLevel`, `waveformLineWidth` → `vizLine`,
    `waveformFadeEdges` → `vizFade`, `waveformFadeWidth` → `vizFadeWidth`) and reads the old engines' keys once into what
    they drew, and Sensor group's `auto` → `mode`, and stores FPS monitor's Trend view with its sparkline on (what it drew). A widget with an own colour in a row that now follows a palette role
    gets Widget colors set to custom, so nothing repaints. Weather's Forecast preset no longer sets 7 forecast days.
    Sensor group's temperature unit also applies to auto-discovered temperatures.
  - Version 9: a Custom gauge panel widget's width is its own `width` and a Gauge panel widget's ring size its own `size`, no
    longer `fontSize`, so changing either to another kind no longer carries the size over as a font size (a 140 px text).
    Panels saved earlier (configs, My panels, Library panels, pasted widgets, the Code view) move it on load. A panel
    widget saved before the follow flags keeps its own font size, alignment, colour and decimals (those sections read
    as custom), so nothing renders differently.
- A vector gauge dropped into a canvas zone is baked to frames at the drop, so InfoPanel draws it at once: if baking
  fails the drop is cancelled with the error, and a drop with its bake is one undo step (#47).
- A library gauge with both a spec and frames, dropped on the grid, keeps its frames on the Custom gauge zone for a
  later export (#47).
- The studio spec now says `.gauge.json` is the lab's `VectorGauge` shape, and the concept's `GaugeRender` object is
  internal (#49).
- Component tests run in happy-dom per file (`// @vitest-environment happy-dom`, with a `setViewport` helper), and the
  Gauges page and the narrow-layout sheet now have them (#50).

### Fixed
- "Edit gauge…" over an editor with unsaved changes now asks (Save to library, Discard, Cancel) instead of replacing
  the working copy silently (#48).
- The canvas editor at narrow widths: when the toolbar no longer fits, the sensor source and Compare move into a "More"
  menu instead of being clipped, and the inspector docks, floats or becomes a sheet at the studio's own viewport
  breakpoints, so opening it no longer flips the mode back (#45).
- Library copies made on the Page background or inside the canvas editor now record the real profile, so "jump to
  copy" reaches them; older copies recorded without one are still listed but can't be jumped to (#46, part A: G12).
- Dragging a Library image, video or gauge over a canvas zone no longer shows the red "No room" grid ghost, since the
  zone takes the drop as an item (#46, part A: G14).
- After an import lands, the canvas editor opens on the new zone, as the spec says (#43).
- Opening the Library no longer closes the canvas editor: it stays mounted but hidden (keys off, size kept) and
  returns, with its selection and undo history, when the Library closes, so a Library drag can land in it (#43).
- A font added through Get a font is uploaded once, not once for the canvas and again for My library (#41).
- Exports (`.canvas.zip`, `.infopanel`) save through a native Save As dialog in the desktop app instead of a silent
  browser download; cancelling the dialog does nothing (#42).
- Profile import's XML errors for a bad entity point at its `&`, in text and in attribute values, and a character
  reference beyond Unicode is reported instead of crashing the parser (#52).
- The server accepts `PORT=0` (a free port, logged on start); its test uses it, so it no longer races another process
  for the port it picked (#51).
- Imported canvases no longer count against the config's 5 MB cap, so several imports save again: each is stored as
  its own file under `canvases/` in the data folder and the config holds a reference. An existing config moves its
  canvases on the studio's first save; older builds then refuse to overwrite it (#44).

## [1.1.0] - 2026-10-19

### Changed
- The project is now **InfoPanel Studio** (formerly InfoPanel Dashboard): the repo, the package name, the page
  title and the desktop app's messages. Config, its folder (`%LOCALAPPDATA%\InfoPanel\Dashboard`), the browser
  storage key and the server's `/api/health` app id are unchanged, so existing setups keep working.
- A config export is saved as `infopanel-studio-config.json`; older exports still import.
- The island shows the agent activity beside the waiting badge (`15:17 · Codex · api · ● 1`) instead of dropping it;
  the activity text shortens first when the pill is narrow, the time and the badge never do (#17).

### Added
- In-app updates: the desktop app checks GitHub releases shortly after it starts (a setting turns it off), the tray
  offers `Update to vX.Y.Z…`, and Settings has an Updates card to check now and install. Installing stops the
  app's server, runs the installer and restarts the app. Updates are verified against the project's updater key (#29).
- Coding Agents shows each session's cost and model, dims limits the agent has not reported lately and resets
  expired windows, projects when a window would fill at its pace so far, and this week's tokens by model and
  project with today's by type (#18).
- Coding Agents reads per-project and per-model token shares and lists live Claude Code sessions from
  `~/.claude/sessions`, all from local files.
- CI builds and tests every pull request and `main`; pushing a `vX.Y.Z` tag builds the Windows installer and
  publishes a GitHub release.
- InfoPanel profile import: a canvas zone that draws `.infopanel` profiles as InfoPanel does, with live sensors,
  a sensor remap step, and export back to `.canvas.zip` or `.infopanel`.
- Canvas zone editor with an item tree, a toolbar and an InfoPanel inspector.
- Library page: My library on the server (images, fonts, gauges, panels, canvases), profile assets and fonts,
  Get a font, and drag to the canvas.
- Gauges page with a gauge editor, image-sequence tools and a **Custom gauge** widget.
- Desktop app (InfoPanel Studio): a Tauri installer with its own Node and server, a tray, start at login and a
  debug mode.
- Studio logo and favicon; resizable left panel; widget editing with a quick bar, one-column inspector and a
  bottom sheet on narrow screens.
- Coding Agents widget (rings, heatmap, wide layouts) with Claude Code and Codex session status.
- Dynamic Island on profiles, with more sources, dashboard notices, look options and a Timer widget.
- Steam Friends widget; summary card, content-aware widget fit and drive labels.
- Network speed units, smooth graphs, show title, skin gallery, surface and theme swatches, profile radius.
- Alerts for sensor thresholds and Windows notifications.
- Profile pages, a control channel and kiosk page navigation.
- The studio redesign: rail, top bar, tabbed inspector, the template widget library and a real audio visualiser;
  panels on the style system with a visual panel editor; the System widget and shared style options.
- A standalone server, the Data API URL setting, and Wave Link and forecast data from the native InfoPanel
  plugins.

### Fixed
- The image proxy follows redirects by hand and checks every hop, so an https image URL can no longer
  redirect it to plain http on the LAN or a metadata address (#26).
- Coding Agents draws its full layout in 2x2 and 2x4 cells instead of only the summary card (#21).
- Coding Agents rings beside the sessions keep their reset times, in a line under each ring when there is no room
  beside them (#22).
- Token usage appears as soon as the server's first scan finishes, instead of up to 30 seconds after a restart.
- "Use it for this session" is only offered for, and only adopts, a node.exe owned by the current user, so
  another user on the machine cannot squat the port and be loaded with the studio's IPC capability (#27).

### Removed
- The legacy widget modules; zones that still name one are migrated to its template on load.
