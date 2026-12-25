# InfoPanel Studio by Themely

> **This is InfoPanel Studio 1.x, and nothing new is made for it any more.** Its last version, 1.4.0-beta.9, already called itself Sidegrid, so that is the name you see in the app. [Sidegrid](https://sidegrid.themely.dev) is the program that comes after it, and is on the [main branch](https://github.com/F3NN3X/sidegrid).

[![Latest release](https://img.shields.io/github/v/release/F3NN3X/sidegrid?include_prereleases&label=release)](https://github.com/F3NN3X/sidegrid/releases)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078d4)

Build a control panel for your second screen: a live dashboard for a small panel, a second monitor or any browser on your network.
You lay out widgets in the studio, its editor, and a local server serves the result as a full screen page that updates as your sensors change.

[InfoPanel](https://github.com/habibrehmansg/infopanel) is a separate app that InfoPanel Studio can read sensors from and show its screens in.
Everything runs on your PC and needs no account. [Themely](https://themely.dev), the marketplace for widgets and themes, is optional.

![InfoPanel Studio with a wide sensor screen open in Edit](docs/images/studio.png)

## What you get

- A studio to design screens: drag widgets onto a grid, resize them, undo any edit, and see saved changes appear on the display within about a second.
- 71 widgets for system load, temperatures, fans, drives, network, frame rate, clocks, weather, calendars, media and more. Most come with presets (named views with a size and settings), and you can save your own. A library holds your own panels, styles, presets, gauges, images, videos and fonts.
- Your own widgets: the Widgets page builds a recipe from Studio's blocks with no code, imports and exports widget packages, and can show the weather for places you choose (from Open-Meteo, no plugin). Developers can add code widgets, which run only when signed by a key you trust in Settings > Widget publishers.
- A Marketplace for widgets and themes from Themely: browse, sort by downloads or rating, install after seeing what a package may do, keep packages updated automatically, and sign in for paid ones. Authors test their own package folders live under Developer before they publish (see [docs/publishing-packages.md](docs/publishing-packages.md)).
- 25 screen templates to start from, each made for a standard, wide, strip or tall panel.
- Themes: one place to set colours, type, shape and spacing for every screen, one screen or one page, with ready-made skins and palettes you can save as your own.
- InfoPanel import. Open an `.infopanel` profile as a screen and edit it in a canvas editor. Studio does not write `.infopanel` files.
- A kiosk page for your panels: open it in InfoPanel's Web Page mode, in a browser, or on any device that can reach the server.
- A Dynamic Island and alerts: a pill at the top of the kiosk that shows the time or a live value and opens for alerts such as a Data API disconnect.
- Coding agents: show what Claude Code and Codex are doing, live, on widgets. It is off until you turn it on in Settings.
- A Windows app with a tray icon that keeps the server running with the window closed, can start at login, and updates itself from GitHub releases on a stable or beta channel.

Help is built into the app, under Help on the rail.

## Install

1. Download `Sidegrid_<version>_x64-setup.exe` from the [last release](https://github.com/F3NN3X/sidegrid/releases/tag/v1.4.0-beta.9) and run it.
2. It installs for your user only, so it needs no admin rights. The installer is unsigned, so Windows SmartScreen warns on the first run.
3. Start it from the Start menu. Installed over an earlier version, it takes its place and keeps your screens and settings. The first time it opens with no saved dashboard, a short setup walks you through connecting the Data API and making a first screen.

After that the app checks for updates by itself. Settings > Updates lets you pick the channel (stable or beta), turn the check off or download in the background. Settings > Changelog lists the last 10 releases.

Your dashboards are stored in `%LOCALAPPDATA%\dev.themely.sidegrid\Dashboard`.

## Requirements

- Windows 10 or 11, 64 bit.
- A data source with the Data API, installed and running: **InfoPanel** (with the Data API turned on in its Settings, at `http://127.0.0.1:3921` by default) or **Rust Panel** (with `enabled = true` under `[api]` in `%LOCALAPPDATA%\RustPanel\config.toml`, at `http://127.0.0.1:39210` by default). That is where every sensor value comes from. Both serve the same Data API, so a layout works with either. The setup finds whichever is running, and you can pick a preset or set the address and port in Data › Connection.
- Wave Link needs no plugin: Studio connects to Wave Link itself. A Weather widget with a place chosen fetches its own weather (no plugin); one with no place still reads the `yr-weather-plugin` (or the OpenWeatherMap `weather-plugin`). Alerts from Windows notifications need `InfoPanel.Notifications` 2.0 or newer.

## Quick start

1. Open the studio, press Screens on the rail, then New.
2. Pick a template, pick the size of your panel, and press Create screen.
3. In Edit, add or move widgets. Any widget with a sensor has a Data tab to choose the reading.
4. Open Settings > Server and copy the kiosk URL.
5. In InfoPanel, make a profile for your panel, turn on Web Page mode and paste the URL. For a particular screen, add `&profile=<profile id>` to it:

```
http://127.0.0.1:3922/?kiosk=1&profile=<profile id>
```

`kiosk=1` hides the header and the studio button. `page=<page id>` pins one page of a profile. Without `profile`, the kiosk shows the screen pinned in the studio, or the one that best fits the window.

## Limitations

InfoPanel Studio never left beta, so there are rough edges.

- It runs on Windows only.
- The sensors come from the data source, InfoPanel (a version with the Data API) or Rust Panel. When it is not installed, not running or its Data API is off, widgets show dashes or zeros. Importing **Installed in InfoPanel** profiles reads InfoPanel's data folder, so it isn't offered when the data source is Rust Panel: import a `.infopanel` file instead. If a sensor is renamed after a driver or hardware change, pick it again in the widget's Data tab.
- A screen from a template was drawn against one PC's sensors. Some widgets may need a sensor picked again on your PC.
- The installer is unsigned, so SmartScreen warns when you first run it.
- The server listens on this PC only until you change Settings > Server to Local network. Other devices can then view the kiosk, but they can edit only if you also turn on Allow editing from other devices.
- Turning on coding agents edits hook entries in `~/.claude/settings.json` and `~/.codex/hooks.json`. Codex asks you to approve the hooks once with `/hooks`.
- Installing an update restarts the app and the server, so the display is blank for about 10 seconds.

Known problems and fixes are in the Help article Common problems. Report bugs and ideas as [GitHub issues](https://github.com/F3NN3X/sidegrid/issues).

## Links

- [Website](https://sidegrid.themely.dev) and the [Themely marketplace](https://themely.dev)
- [Releases](https://github.com/F3NN3X/sidegrid/releases) and the [changelog](CHANGELOG.md)
- [Issues](https://github.com/F3NN3X/sidegrid/issues)
- Help is inside the app. [docs/](docs/README.md) has the customization guide (including the Widgets page and builder), a walkthrough of building a theme pack, the widget catalog, how to write a code widget and the security model.

## For developers

You need Node.js 24 (what CI runs) and a stable Rust toolchain. The test tools accept Node 22 from 22.12, Node 24, and Node 26 or newer; Node 20, 23 and 25 are refused.

```bash
npm install
npm run serve
```

This builds the web app, then runs the server (`sidegrid-server`) on `http://127.0.0.1:3922`. The first run compiles the server. `npm run desktop:build` makes the installer.

`npm test` runs the unit tests, and `npm run verify` runs the checks a change needs (`npm run verify:full` runs all of them). `npm run ship` lands a branch after a full local verify and the pull request's CI, which run side by side.
