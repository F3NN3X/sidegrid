# New since 1.4

This is for you who have Sidegrid 1.4. I have written Sidegrid anew. It doesn't open what you made with 1.4, so read [what it means for your screens](#your-screens-from-14) before you install it.

## What is new

- **Its own window on a monitor.** A monitor of this PC can be a display without InfoPanel or a browser. See [On a monitor of this PC](displays.md#on-a-monitor-of-this-pc).
- **Weather and Steam without plugins.** You connect them in Sidegrid, in the same list as OBS, Twitch and your calendars. See [What you can connect](connections.md).
- **Windows notifications without a plugin.** Sidegrid reads them itself, from the programs you allow. See [A notification of Windows](alerts.md#a-notification-of-windows).
- **Answer a coding agent from any display you choose**, not only on this PC. It is off until you switch it on. See [Answer from a display](coding-agents.md#answer-from-a-display).
- **Try before you install.** A free theme or widget can be seen on your own page first. See [Try one first](packages.md#try-one-first).
- **More kinds of packages.** The Marketplace can bring screens and new data sources, besides widgets and themes. See [The Marketplace](packages.md).
- **Scripts of widgets and themes are shut in**, without your files and without the network. See [Settings](settings.md).

## What is gone or different

- **InfoPanel profiles** can't be imported or edited.
- **Panels, components and styles** that you saved, and your own CSS, are gone. A look is now [a theme](themes.md), and a widget of your own is made of [parts](own-widgets.md).
- **The gauge editor**, and the gauges you made with it, are gone. A widget of your own can have [a gauge](own-widgets.md) as one of its parts.
- **Code widgets** of 1.4 don't run. A widget can still have a script, which runs shut in.
- **Widgets, themes and plugins made for 1.4** don't work, also those from Themely.
- **Pages don't turn by themselves after a time.** A page changes by a [rule](sidegrid.md#rules), a touch or a key.
- **A screen no longer switches with the program in front.**
- **Double tap is gone.** Tap, hold and swipe are left.
- **Stream chat can only be read.** You can't send a message from a display.
- **Batteries** come only from Rust Panel, with its Battery plugin.
- **The widgets Processes, Text File, Bluetooth and Departures** aren't there.
- **Addresses of displays are new.** What shows your screen in InfoPanel, Rust Panel or a browser has to be added again, see [Displays](displays.md).
- **The Stream Deck has a new plugin**, called Themely, published together with the first version that is no beta. You place its keys anew. A remote or a script made for 1.4 doesn't work. See [Remotes](remotes.md).

The sensors still come from Rust Panel or InfoPanel, one of which has to run beside Sidegrid.

## Your screens from 1.4

Nothing of 1.x is carried over by itself. The new Sidegrid comes in the place of 1.4, under the same name. What you made with 1.4 stays on your disk, in `%LOCALAPPDATA%\dev.themely.sidegrid`, and nothing in it is changed.

> [!WARNING]
> Don't uninstall 1.4 before you install the new Sidegrid. If you do, leave the box for the application data empty: with it, 1.4 deletes everything you made.

If you used coding agents in 1.4, its lines stay in their settings until you [take them over](coding-agents.md#take-over-from-sidegrid-1).

## Go back to 1.4

1. To keep what you made in the new Sidegrid, [make a backup](files-and-backups.md#make-a-backup) and save it elsewhere.
2. If you took over your coding agents, [give them back](coding-agents.md#go-back-to-sidegrid-1).
3. Uninstall Sidegrid in Windows, under **Settings › Apps**. Leave its box for the application data empty.
4. Install [Sidegrid 1.4](https://github.com/F3NN3X/sidegrid/releases/tag/v1.4.0-beta.9). Your screens of 1.4 are there again.

Always uninstall the new Sidegrid before you install 1.4. Both keep what you made in the same folder, so if you later uninstall 1.4 with its box ticked, what you made with the new one is deleted too.
