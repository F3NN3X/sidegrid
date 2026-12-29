# Coming from InfoPanel Studio

Sidegrid replaces InfoPanel Studio, whose last version was already named Sidegrid. It can't open InfoPanel Studio files. Before installing, read [what happens to your screens](#your-screens-from-infopanel-studio).

InfoPanel, without Studio, is another program, by somebody else. Sidegrid can read the sensors of its version 2, and nothing of 1.x.

## If Windows calls it InfoPanel Studio

Look in Windows Settings under **Apps › Installed apps**. Installing Sidegrid replaces only the last version, 1.4.0-beta.9, which Windows calls Sidegrid. Every earlier version, such as 1.3.0, is called InfoPanel Studio there and stays installed beside Sidegrid. Both apps use port 3922, so they can't run at the same time.

1. In InfoPanel Studio, open its settings and turn off **Start at login**. Older versions also need **Save**.
2. Right-click its icon in the system tray and select **Quit**.
3. Install and open Sidegrid.

If Sidegrid says **Port in use by another app**, InfoPanel Studio is still running. Quit it, then try again.

Sidegrid doesn't change your InfoPanel Studio files. They stay in `%LOCALAPPDATA%\InfoPanel\Dashboard`.

## What is new

- **A window on its own monitor.** A monitor of this PC can be a display without a second program or a browser. See [Monitor on this PC](displays.md#monitor-on-this-pc).
- **Weather and Steam without plugins.** You connect them in Sidegrid, in the same list as OBS, Twitch and your calendars. See [What you can connect](connections.md).
- **Windows notifications without a plugin.** Sidegrid reads them itself, from the programs you allow. See [Windows notifications](alerts.md#windows-notifications).
- **Answer a coding agent from any display you choose**, not only on this PC. It is off until you switch it on. See [Answer from a display](coding-agents.md#answer-from-a-display).
- **Try before you install.** A free theme or widget can be seen on your own page first. See [Try one first](packages.md#try-one-first).
- **More kinds of packages.** The Marketplace can bring screens and new data sources, besides widgets and themes. See [The Marketplace](packages.md).
- **Widget and theme scripts are isolated**, without access to your files or the network. See [Settings](settings.md).

## What is gone or different

- **InfoPanel profiles** can't be imported or edited.
- **Panels, components and styles** that you saved, and your own CSS, are gone. A look is now [a theme](themes.md), and a widget of your own is made of [parts](own-widgets.md).
- **The gauge editor**, and the gauges you made with it, are gone. A widget of your own can have [a gauge](own-widgets.md) as one of its parts.
- **Code widgets** don't run. A widget can still have a script, which runs shut in.
- **Widgets, themes and plugins made for InfoPanel Studio** don't work, also those from Themely. Look for their new versions in [the Marketplace](packages.md).
- **Pages don't turn by themselves after a time.** A page changes by a [rule](sidegrid.md#rules), a touch or a key.
- **A screen no longer switches with the program in front.** A page of it can, with a [rule](sidegrid.md#rules).
- **A double tap can't have an action of its own** any more. Tap, hold and swipe can. Some actions ask for a second tap to be sure.
- **Stream chat can only be read.** You can't send a message from a display.
- **Wave Link** channels have one volume and one mute for all mixes. You can't set them for each mix.
- **The Web page widget** keeps you signed in only to sites you allow, and only in a display window of the Sidegrid app. See [Sidegrid's own browser](own-widgets.md#sidegrids-own-browser).
- **Batteries** come only from Rust Panel, with its Battery plugin.
- **The widgets Text File, Bluetooth and Departures** aren't there.
- **Addresses of displays are new.** What shows your screen in Rust Panel or a browser has to be added again, see [Displays](displays.md).
- **The Stream Deck has a new plugin**, called [Themely](https://github.com/F3NN3X/themely-streamdeck/releases). You need to add its keys again. A remote or a script made for InfoPanel Studio doesn't work. See [Remotes](remotes.md).

The sensors come from Rust Panel or [InfoPanel 2](values.md#from-infopanel-2), one of which has to run beside Sidegrid.

## Your screens from InfoPanel Studio

Windows treats the last version and Sidegrid as the same app, so installation replaces it. Your old files stay in `%LOCALAPPDATA%\dev.themely.sidegrid`. The new app uses its own `v2` subfolder and doesn't import those files.

> [!WARNING]
> Don't uninstall InfoPanel Studio 1.4.0-beta.9, which Windows calls Sidegrid, before you install Sidegrid. If you do, leave the box for the application data empty: with it, everything you made is deleted.

If you used coding agents in InfoPanel Studio, its lines stay in their settings until you [take them over](coding-agents.md#replace-infopanel-studio-entries).

## Go back to InfoPanel Studio

1. To keep what you made in Sidegrid, [make a backup](files-and-backups.md#make-a-backup) and save it elsewhere.
2. If you took over your coding agents, [give them back](coding-agents.md#go-back-to-infopanel-studio).
3. Uninstall Sidegrid in Windows, under **Settings › Apps**. Leave its box for the application data empty.
4. Install [InfoPanel Studio 1.4](https://github.com/F3NN3X/sidegrid/releases/tag/v1.4.0-beta.9). Windows calls it Sidegrid too. Your screens are there again.

Always uninstall Sidegrid before you install InfoPanel Studio 1.4. Both keep what you made in the same folder, so if you later uninstall 1.4 with its box ticked, what you made with Sidegrid is deleted too.
