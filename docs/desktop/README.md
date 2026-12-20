# Sidegrid (desktop app)

A Tauri 2 app that runs the dashboard server itself (`sidegrid-server`, inside the app's process) and opens the
studio in its own window. The kiosk page InfoPanel shows keeps working while the app sits in the tray.

## Build

Prerequisites: Rust stable (MSVC), Visual Studio 2022 Build Tools with "Desktop development with C++"
and the Windows SDK, Node 24 (the test tools accept 22 from 22.12, 24, and 26 or newer). WebView2 ships with Windows 11.

| Command | What it does |
|---|---|
| `npm run desktop:web` | Type-checks and builds the studio into `.cache/desktop/dist` (never `dist/`, which a running dashboard server may be serving) |
| `npm run desktop:prepare` | Builds the release `sidegrid-agent.exe` and fills `src-tauri/resources/` with it and the built studio |
| `npm run desktop:build` | All of the above, then `tauri build`: `src-tauri/target/release/bundle/nsis/Sidegrid_<version>_x64-setup.exe` |
| `npm run desktop:dev` | The same, then `tauri dev` |

Checks for the Rust side, run in `src-tauri/`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`.

The installer is NSIS, per user (no admin) and unsigned, so SmartScreen warns on first run.

## Names

The app was called InfoPanel Studio until 1.4.0-beta.8. What people read says Sidegrid (Sidegrid Studio for the editor). The
repository is F3NN3X/sidegrid (InfoPanel.Studio before; GitHub sends the old address and both update feeds there), and the package
repositories are F3NN3X/sidegrid-plugins and F3NN3X/sidegrid-themes.

Packages are signed over `sidegrid …` domains (`sidegrid package 1`, `sidegrid catalog 1`, `sidegrid theme pack 1` and the rest), the
owner's publishers are `infopanel` (the data source's name, kept from being taken) and `sidegrid`, widgets import
`sidegrid/widget-sdk`, and Themely knows the app by the client id `sidegrid`. A package signed over the earlier `infopanel-studio …`
domains no longer verifies: it is signed again.

Backups (`sidegrid-config.json`), profile files (`sidegrid-profile`), what the browser stores, the health route's app id and the
name the Stream Deck app pairs with already say Sidegrid. Backups, profile files and stored values an earlier version wrote still
open, and the Stream Deck app asks once more to trust the app under its new name.

Windows knows the app as Sidegrid, by Themely: `sidegrid.exe` in `%LOCALAPPDATA%\Sidegrid`, the identifier `dev.themely.sidegrid`,
`sidegrid-agent.exe` for the agents' hooks, and an installer named `Sidegrid_<version>_x64-setup.exe`. Installing it over InfoPanel
Studio takes the old install away (`src-tauri/windows/hooks.nsh`): its files, its uninstall entry, its startup entry, and its Start
menu and desktop shortcuts, which Sidegrid's replace. The first start then copies the old settings, logs, WebView2 profile (without
the browser's caches) and dashboard folder to the new places, checks the copies and switches to them; the next start deletes the old
folders (`src-tauri/src/paths.rs` `moves`, `sidegrid-server/src/folder_move.rs`). A copy that fails stops the start with a message,
and the next start tries again. The agents' hooks are rewritten for the new helper once the server runs.

`tests/brand.test.ts` fails when the earlier name shows up anywhere else in the app's text: `src/`, the HTML pages and the Rust code,
comments left out. [themely-contract.md](../themely-contract.md) is a mirror of Themely's document and changes there first.

InfoPanel without "Studio" is the data source, a separate app, and keeps its name everywhere.

## Where things live

| What | Where |
|---|---|
| App settings | `%APPDATA%\dev.themely.sidegrid\settings.json` |
| Copies of a settings file the app couldn't use | `settings-recovery\` beside `settings.json` |
| Logs (`app.log`, `server.log`, `metrics.csv`) | `%LOCALAPPDATA%\dev.themely.sidegrid\logs\` |
| Dashboard config, assets, alerts | `%LOCALAPPDATA%\dev.themely.sidegrid\Dashboard\` (`%LOCALAPPDATA%\InfoPanel\Dashboard\` until 1.4.0-beta.8) |
| Installed packages, unpacked folders, the marketplace record | `packages\`, `packages-unpacked.json` and `marketplace.json` in the dashboard folder above |
| The Themely sign-in (owner-only) | `%LOCALAPPDATA%\dev.themely.sidegrid\themely-signin.json`, beside `agent-hook.key` |
| Bundled files | `<install dir>\app\dist\` (the built web app), `<install dir>\sidegrid-agent.exe` |

## Settings

Open them from the tray or the Settings item at the bottom of the studio's rail (**Settings › App**). The start screen opens them in their own window when the server is stopped or in trouble.

Every change saves at once; there is no Save button. They have a sidebar (the separate window also has search with Ctrl K) with these pages, in five groups (the start screen's own Settings window has 11 of the 14: no Connections, Dashboard or Studio): App
(General, Server, Connections, Coding agents, Updates), Studio and dashboard (Dashboard, Studio), Troubleshoot
(Diagnostics, Logs), Sidegrid (About, Changelog) and Advanced (Actions, Touch, Widget publishers).

If `settings.json` can't be read or doesn't parse (for example after it was saved as UTF-16 or is locked by another
program), the app doesn't write over it. It copies the file to `settings-recovery\`, checks the copy, and runs on the
defaults in memory: the server stays stopped and start at login stays as it was. A file another program holds open is
tried again for about 2 seconds first. Settings opens, on a launch at login too, with a red bar that says why, with
**Show file**, **Show backup** and **Reset to defaults**. Reset only works while the copy still matches the file, and
leaves start at login as it is; if no copy could be made, fix or remove the file yourself and restart the app.

- **General:** app zoom (80 to 150 percent; Ctrl +, Ctrl - and Ctrl 0 in the settings window; the studio keeps
  Ctrl + `=` / `-` for canvas zoom), start at login (default on, starts hidden in the tray), open the studio on
  launch, start the server on launch, close to tray, remember window size and position, refresh the Studio
  (reload it now and then while unfocused), release the hidden studio (close its page after 1 minute, 10 minutes
  (default), an hour or never in the tray), reduce studio animation when unfocused (default on: after a minute
  unfocused the canvas runs at 5 fps and ambient effects pause), open the studio in (the app window, Microsoft Edge
  in app mode, or the default browser) and Design preview data (live, frozen, or frozen when unfocused). **Run setup** opens the studio the
  setting selects and files a one-use request for it to open the first-run setup; the row says it is waiting, that
  the setup opened, or, after two minutes or a failure, that it did not and offers **Try again**.
- **Server:** start, stop and restart; who can connect (this computer only on 127.0.0.1, or the local network on
  0.0.0.0 with the LAN IP shown); the port (default 3922); on the network, extra allowed host names and Allow editing
  from other devices (default off: other devices view, only this computer changes data); restart automatically
  after a crash (default on); the kiosk URL. The port, who can connect, the allowed host names and debug
  mode are read when the server starts, so changing one shows a restart bar (Undo or Restart server).
- **Updates:** the installed version, the Stable or Beta channel, "Check for updates at startup" (default on; one
  check about 15 seconds after launch, in the background), "Download in the background" (default off), and Check now / Download /
  Restart and update. A found update also shows in the tray as `Update to vX.Y.Z…`. Installing happens only on Restart and update (the download is kept in memory for the session). It stops the app's
  server, runs the installer and relaunches the app.
- **Coding agents:** off by default. Connect coding agents writes the Claude Code and Codex hooks (backing up
  `~/.claude/settings.json` and `~/.codex/hooks.json`), pointing at the app's `sidegrid-agent.exe` and the current
  port. They are rewritten after a port change or an app update, and removed when you turn it off or
  uninstall the app.
- **Connections, Dashboard, Studio, Actions, Touch and Widget publishers:** where the data sources and integrations are
  set up, the defaults for the app and every kiosk, the editor preferences of this device, the action runner, the touch panels (experimental) and the keys code widgets
  must be signed by; each is described in the Help article of the same name.
- **Diagnostics, Logs, About and Changelog:** debug mode (see below), the live logs of the server, app and studio, versions and file locations, and the bundled changelog.

## Releases and updates

Pushing a `vX.Y.Z` tag runs `.github/workflows/release.yml`, which builds the installer and publishes it with its
`.sig` and `latest.json` (the manifest the app reads from `releases/latest/download/latest.json`). The beta channel
reads the same file from the fixed `updater-beta` release; its job (`tools/ci/feed-sync.mjs`) replaces it only when
it can read the current one and it is not newer, stops without writing when it cannot, and keeps the replaced copy as
the `known-good-feed-<attempt>` workflow artifact (restore with `gh release upload updater-beta <saved latest.json> --clobber`). Update packages
are signed with Tauri's updater key, not a Windows code-signing certificate: the public half is in
`tauri.conf.json` (`plugins.updater.pubkey`), the private half is the repository secret
`TAURI_SIGNING_PRIVATE_KEY` (the workflow fails early without it). Never commit the private key. Losing it means
installed apps can no longer verify updates, so keep a copy outside the repository. A local `npm run desktop:build`
does not make updater artifacts and needs no key.

## Another server on the port

If another program holds the chosen port, the app leaves it alone. When it answers `/api/health` as a dashboard
server, the start screen says another Sidegrid server is running; if that server is an `sidegrid-server` of
your own user (for example from `start-dashboard.bat` or `npm start`), it offers "use it for this session".
Anything else is just another program on the port: the start
screen says the port is in use and offers the next free one. Close `start-dashboard.bat` yourself, and remove it
from Windows startup once the app is installed.

## Window

The windows have no native frame. The studio's top bar is the main window's title bar: drag it by
its empty space, double-click to maximize, and use the minimize, maximize and close buttons at its
right end (close hides to the tray). The start and settings pages have a matching bar with the logo.

While the studio window is hidden to the tray or minimized, its webview is suspended (WebView2 `TrySuspend`, else a
Low memory target) after the page is flushed, and resumed before it shows again. Kiosk view on screen is never
suspended. A window hidden to the tray for long enough (**Release the hidden studio**, 10 minutes by default) is
destroyed after a flush, and rebuilt when the tray shows it. A minute after the visible studio loses focus, the shell's
`studio-focus` event slows its animation (**Reduce studio animation when unfocused**).

**Open the studio in** a browser instead (Edge in app mode, or the default browser) and the app runs no studio
window at all: the tray, a second launch, Open the studio on launch and Settings' links open
`http://127.0.0.1:<port>/?studio=1` there, after starting the server if it is stopped (if it can't start, the app
window's start page shows why). Edge is found from the registry (`App Paths\msedge.exe`); without it the default
browser opens, with a warning in the log. A browser can't be told to focus a tab, so while a studio is connected to
the server another open asks first (Open another / Cancel). Help follows the setting; Settings and Kiosk view stay
app windows (in the browser studio, Kiosk view opens the kiosk in a popup). Hiding a browser tab or closing
the desktop window requests a save only after the server copy has been read and edits are pending.
The browser asks before closing with unsaved changes. A save request can still fail, so wait for **Saved**.
For offline edits or conflicting saves, see [Saving and recovering edits](../customization-guide.md#saving-and-recovering-edits).
A non-Chromium default browser may render the preview a
little differently from InfoPanel's WebView2; Settings says so when it can tell. A Dashboard or Studio setting changed
in the app's Settings window reaches a browser studio through the server's config stream (it fetches the patches it
missed, also when that studio created the first saved copy). When the server no longer keeps every change it missed
(after a server restart, or more than 50 changes), a studio with no unsaved edits reads the saved copy again, and one
with unsaved edits saves only if nothing else changed; otherwise it stops and offers its draft. Design preview data is
kept on the server (`studio-prefs.json`), so both windows share it.

## Debug mode (errors and leaks)

Turn it on in the settings page, or for one run with `--debug` or `SIDEGRID_DEBUG=1`.

- `app.log` switches to debug level: probes, server start and exit, settings, IPC calls, window and tray
  events, and the studio's errors, warnings and unhandled rejections (rate-limited).
- `server.log` gets every request (method, path, status, ms) and SSE connects and disconnects;
  `GET /api/debug/stats` (loopback only) returns memory, open SSE clients, the runtime's tasks and
  workers, and timer delay.
- Every 30 s a sample (the app's, which includes the server, and the WebView2 processes' memory, the server stats, the
  studio's JS heap, DOM nodes and open EventSources) goes to `metrics.csv` and to the Diagnostics table in
  the settings window's Diagnostics page. A series is flagged "growing" when it rose in at least 80% of the samples over the
  last hour and by more than 20%.
- Open DevTools from the settings page (debug mode only).
- **Open WebView2 task manager** (Diagnostics, any mode) shows memory and CPU per WebView2 process (renderer, GPU
  and the rest), to tell which one grows. `node tools/perf/metrics-trend.mjs` summarises `metrics.csv` over time.

Timer delay figures on Windows sit around 15 ms at idle: that is the timer resolution, not a stall.

The server runs in the app's process: its lines (target `server`) still go to `server.log`,
with the app log's `[date][time][server][LEVEL]` prefix; the Server page's Memory is the app's; in `metrics.csv` the
`sidecar.*` columns (from the removed Node server process) stay empty (`app.rssMb` is the figure), `server.memory.rss` is the app's too, the V8 heap
columns are empty, and `server.eventLoopDelayMs.p99` is the runtime's scheduling delay.

## Testing without touching the live setup

| Variable | Effect |
|---|---|
| `SIDEGRID_CONFIG_DIR` | Where the app keeps `settings.json` and its logs, and the WebView2 profile (`EBWebView/`), so a test run never shares the installed app's profile or its running WebView2 |
| `SIDEGRID_DATA_DIR` | Passed to the server as `DASHBOARD_DATA_DIR` (its own config and assets) |
| `SIDEGRID_DEBUG=1` | Debug mode for this run |
| `SIDEGRID_CDP_PORT` | In debug builds only (never a release build), adds `--remote-debugging-port` to WebView2, so Playwright can attach (`connectOverCDP`) |
| `SIDEGRID_BROWSER_PROFILE` | In debug builds only: a `--user-data-dir` for the Edge (and stand-in browser) the browser studio opens, so a spec never opens your own browser profile |
| `SIDEGRID_BROWSER_EXE` | In debug builds only: a Chromium that stands in for the default browser (Open the studio in › Default browser) |

Seed the config folder with a `settings.json` that uses a spare port, `"startAtLogin": false` and
`"agents": { "enabled": false }`. Quit an installed Sidegrid first: the app is single-instance, so a
running one takes the launch.

The debugging port opens only when WebView2 starts a browser process of its own: not while another app's process
holds the same profile (the reason for the profile under `SIDEGRID_CONFIG_DIR`), and not with `USERPROFILE`
pointed at another folder. To try the agent toggle with a temp `USERPROFILE` (the app then writes the hooks
there), leave `SIDEGRID_CDP_PORT` out.

The `desktop` Playwright project (`tests/desktop/`, Windows only) does all of this: build with
`npm run desktop:web && npm run desktop:prepare && npx tauri build --debug --no-bundle`, then
`npx playwright test --project=desktop`.
