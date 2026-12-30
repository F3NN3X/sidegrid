# Settings

What is true for all of Sidegrid is in a window of its own: `Ctrl+,` opens it, as does the last icon on the left of the studio. `Ctrl+F` searches it. In a browser, what only the Sidegrid app can change is left out.

Most settings apply immediately. Press `Ctrl+Z` to undo. **Let other devices connect** and **Port** require confirmation and can't be undone with `Ctrl+Z`. Displays pause briefly. Edit individual screens, displays and sources in Studio.

<!-- made: settings -->

## Start

- **Start with Windows.** Sidegrid starts in the system tray when you sign in and reconnects your displays.
- **Open the studio when Sidegrid starts.** When off, open Studio from the system tray or launch Sidegrid again.
- **Stay in the tray when the last window closes.** When off, closing the last window quits Sidegrid and stops your displays.
- **Remember window positions.** Restore each window's size and position.
- **Enable the sidegrid command.** Check, preview and package widgets and themes from the terminal. Adds a folder to PATH until Sidegrid is uninstalled.
- **Initial setup.** Set up values, a display and a screen. Keep your current settings.

## Appearance

- **Studio appearance.** Screen themes control how your displays look.
- **Size of text and buttons.** Applies only to Sidegrid windows. Display size stays the same.

## Units and time

- **Temperature.** In °C or °F.
- **Wind.** In m/s, km/h, mph or knots.
- **Network speed.** Choose bits or bytes for network speeds. Drive speeds always use bytes.
- **Clock.** Applies to clocks that don't specify a format.
- **Seconds on the island.** Applies unless the island overrides it. Clock widgets have their own setting.
- **Date language.** The names of days and months, and their order.
- **First day of the week.**

## Network

- **Server.** Displays reconnect automatically after a restart. This takes a few seconds.
- **Restart the server automatically if it stops.** When off, open Sidegrid from the system tray to reconnect your displays.
- **Let other devices connect.** Allow displays on your local network or VPN, such as Tailscale. When off, only this PC can connect.
- **Secure connection (https).** Encrypts what goes to other devices, and lets a tablet stay awake. Each device needs Sidegrid's certificate once. Addresses with http:// go on working.
- **Allow editing from other PCs.** Pair a PC in Screens to let it edit screens, widgets, themes and your library in a browser. Turning this off disconnects all remote editors immediately.
- **Port.** Change this only if another app uses the same port.
- **Addresses for other programs.** For a script or an app that controls your displays or reads values. Each program needs its own key.
- **Other hostnames for this PC.** Enter names your router or DNS server assigns to this PC.
- **Local web addresses.** Allow the Web page widget to open these local addresses. Reload each display to apply changes. When other devices can connect, anyone on your network can see these addresses.
- **Sensor app address.** Enter a Rust Panel or InfoPanel 2 address. Leave blank to detect a local app or choose one in Data sources.

## Touch

- **Read touchscreens over USB.** Turn off to release all configured USB touchscreens. Turn on to reconnect them with the same settings.
- **Touchscreens on this PC.** Windows handles most touchscreens automatically.

## Updates

- **Current version.** Version numbers show the year, month and day, then the release number for that day.
- **Update channel.** Beta versions arrive earlier and may have bugs. You'll still get stable releases.
- **Check for updates.** Check at startup and daily. Sidegrid asks before installing.
- **Download updates in the background.** Turn off to download updates only when you choose to install them.
- **Update packages automatically.** Only Themely packages that request no new permissions update automatically. If off, update them in Marketplace. Sidegrid still checks for withdrawn packages.

## Backups

- **Create a backup.** Saves screens, widgets, themes, library, displays, connections and settings on this PC. Excludes passwords and keys.
- **Scheduled backups.** Daily at 12:00, or Mondays at 12:00. If the PC is off or asleep then, Sidegrid makes one backup when it's back.
- **Scheduled backups to keep.** Each new scheduled backup deletes the oldest scheduled ones above this number. Other backups aren't affected.
- **Saved backups.** Sidegrid backs up before updates and restores, and keeps the last ten of those. All others, except scheduled ones, stay until you delete them.
- **Import a backup.** Sidegrid checks the file and adds it to the list. Nothing changes until you restore it.

## Safety

- **Widget and theme scripts.** Scripts run without file or network access. Turn off to disable scripted widgets and effects.
- **Start programs from a display.** Anyone at a display can run the programs below on this PC using your account.
- **Allowed programs.** Only the program and arguments you approve can run. Displays can't add arguments.
- **Start games from a display.** Anyone at a display can start the games on this PC. Start programs from a display must be on too.
- **Your own games.** Add games that Steam, Epic and Xbox don't have. They appear in the widgets Games and One game.
- **Signed-in web pages.** Sites that may keep you signed in on a Web page widget. Anyone at a display with one can use it as you.
- **Test without starting programs.** Button presses appear below. No programs or games start.
- **Program launch history.** Shows the last 200 attempts and their displays, newest first. History stays on this PC and isn't backed up.
- **Twitch buttons.** Anyone at a display can make clips and markers, change your title and category, run ads and give shout-outs. Afterwards, sign in to Twitch again in Data sources: it asks for these rights.
- **Streamer.bot actions.** Anyone at a display can run the actions that you put on its buttons. An action can do anything that you made it do in Streamer.bot.
- **Let scenes change monitors and wallpaper.** Anyone at a display can run a scene of yours that arranges your monitors as you remembered them, or sets a picture of your library as Windows' wallpaper. Changed monitors go back after 15 seconds unless you choose Keep.
- **Start and stop the stream in OBS or Meld Studio.** Anyone at a display can start or stop your live stream by holding a button.
- **Answer coding agents from a display.** Anyone at an enabled display can approve file changes or run programs on this PC. Enable individual displays in Screens.

## Troubleshoot

- **Log.** New entries appear at the bottom. Scroll up to pause automatic scrolling. Check for personal names and addresses before sharing.
- **Enable detailed logging.** Turn on, repeat the steps that caused the problem, then check the log.
- **Developer tools.** Available while detailed logging is on. Use to debug widgets or Studio.
- **WebView2 Task Manager.** See CPU and memory use by window and page. Ending a process can blank or reload its window.
- **Diagnostic report.** Review versions, system status and filtered log entries. Sidegrid doesn't send the report automatically.
- **Data folder.** Your screens, themes, pictures and settings are in one folder.
- **Report a problem.** Describe what happened and attach the report if needed. GitHub issues are public.
- **Reset everything.** Creates a backup, then removes screens, settings, displays and connections. Review the full list before resetting.

## About

- **Sidegrid.** The version you have.
- **What's new.** What changed in each version.
- **Licences.** Sidegrid is made with the work of many others.
- **Website.** Sidegrid on the web.

<!-- end -->
