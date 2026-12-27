# Settings

What is true for all of Sidegrid is in a window of its own: `Ctrl+,` opens it, as does the last icon on the left of the studio. `Ctrl+F` searches it. In a browser, what only the Sidegrid app can change is left out.

A setting is saved and used at once, and `Ctrl+Z` takes it back. Two wait for a button that comes under them, and `Ctrl+Z` leaves them: **Let other devices connect** and **Port**. Your displays stand still for a moment then. What belongs to one screen, one display or one source is not here but where that thing is.

<!-- made: settings -->

## Start

- **Start with Windows.** It starts in the tray when you sign in, so your displays come on by themselves.
- **Open the studio when Sidegrid starts.** Off: only the tray. Start Sidegrid once more, or use the tray, to open the studio.
- **Stay in the tray when the last window closes.** Your displays go on. Off: Sidegrid ends then, and your displays with it.
- **Remember where windows were.** Each window opens at the size and place it had.
- **The sidegrid command in the terminal.** For whoever makes widgets and themes: it checks, draws and packs them. A folder of its own is added to your PATH for it, and goes from there with Sidegrid.
- **The first start.** Your values, a display and a screen, step by step. What you have stays as it is.

## Look

- **Sidegrid's own windows.** What a display looks like is its theme.
- **Size of text and buttons.** In Sidegrid's own windows. The displays stay as they are.

## Units and time

- **Temperature.** In °C or °F.
- **Wind.** In m/s, km/h, mph or knots.
- **Network speed.** Bits are what internet connections are sold in. Drives stay in bytes.
- **Clock.** Everywhere a time is shown, except on a clock that has a choice of its own.
- **Seconds on the island.** Where the island has no choice of its own. A clock on a card has its own setting for it.
- **Language of dates.** The names of days and months, and their order.
- **First day of the week.**

## Network

- **The server.** Your displays get everything from it. When it starts again they wait a few seconds and go on by themselves.
- **Start the server again when it stops by itself.** Your displays come back without you then. Off: they wait until you open Sidegrid from the tray.
- **Let other devices connect.** A tablet or a phone in your network can be a display then. Devices in your network get an answer, and in a VPN such as Tailscale. The internet doesn't. Off: only this PC.
- **Other PCs may edit.** A PC that you let in by its code, under Screens, can change your screens, widgets, themes and library in its browser. Off: only this PC, and whoever is connected is out at once.
- **Port.** Another one is only needed when a program on this PC has this one.
- **Other names of this PC.** Sidegrid answers only to names it knows. Add one that your router or your own name server gives this PC.
- **Pages in your own network.** Where the Web page widget may show pages from, beside the internet. A display knows a new one once its page is loaded again. While other devices may connect, every device in your network can see these addresses.
- **Address of the sensor program.** Rust Panel, InfoPanel 2, or the address of Rust Panel on another PC. Left empty, Sidegrid finds one on this PC by itself. It is easier to choose in Data sources.

## Touch

- **Read touchscreens over USB.** Those that a display was set up with. Off: Sidegrid lets every one go at once, for when one makes trouble. What was set up stays, and on again it all goes on.
- **Touchscreens of this PC.** Most need no set-up: Windows handles them.

## Updates

- **This version.** Its numbers are the year, the month with the day, and which one of that day it is.
- **Which versions.** A beta comes sooner and can have faults. With betas you get the finished versions too.
- **Look for updates.** When Sidegrid starts, and once a day. Nothing is installed before you say so.
- **Fetch them in the background.** Then an update is here already when you want it. Off: it is fetched when you install it.
- **Update packages by themselves.** Those from Themely, and only when they want to do nothing more. Off: you update them in the Marketplace. Sidegrid goes on asking Themely what was taken back.

## Backups

- **Make a backup.** One file on this PC with your screens, widgets, themes, library, displays, connections and settings. Passwords and keys are never in it.
- **The backups there are.** Sidegrid makes one by itself before an update, and before it puts another one back. Of those the last ten stay. Any other one stays until you delete it.
- **Use a backup from a file.** From another PC, or one you kept elsewhere. It is looked through and comes in the list. Nothing is changed before you put it back.

## Safety

- **Scripts of widgets and themes.** Some widgets and effects are small programs, also those that others made. Each runs in a closed room, without your files and without the network. Off: such a widget says so instead, and such an effect isn't there.
- **Start programs from a display.** A key on a display can then start the programs below, on this PC and as you. Whoever stands at the display can press it.
- **Programs a key may start.** You allow each one with all it is started with. A display only says which of these it is, and nothing it sends reaches the program.
- **Only write down what would start.** To try your keys: what is pressed is in the list below, and nothing starts.
- **What keys started.** The newest first, with the display it came from. The last 200 are kept on this PC, and are in no backup.
- **Start and stop the stream in OBS or Meld Studio.** A key on a display can do it then. One wrong press, and you are live for everybody or your stream is over.
- **Answer coding agents from a display.** Whoever stands at the display can then let an agent change files or start programs on this PC. It counts for the displays that have it on too, in Screens.

## Troubleshoot

- **The log.** What Sidegrid wrote down, the newest at the end. New lines come by themselves while you are there. Scroll up, and it stays as it is. There can be names and addresses of yours in it: look before you give it to anybody.
- **Write more in the log.** For finding a fault. Turn it on, do what goes wrong once more, and read the log.
- **The browser's tools.** For whoever makes widgets or looks for a fault in the studio. They open only while more is written in the log.
- **What each window uses.** The task manager of WebView2, which draws Sidegrid's windows: the processor and the memory of each window and page. Ending one there makes that window go blank or load again.
- **A report for whoever helps you.** Versions, numbers and how everything is doing, with the lines of the log that name nothing of yours: no names, addresses or keys. You see all of it first, and Sidegrid sends it to nobody.
- **Everything of yours.** Your screens, themes, pictures and settings are in one folder.
- **Something is wrong with Sidegrid.** Say what you did and what you saw, with the report from above. Everybody can read it there.
- **Reset everything.** Your screens, settings, displays and connections go. What is there now goes into a backup first.

## About

- **Sidegrid.** The version you have.
- **What is new.** What changed in each version.
- **Licences.** Sidegrid is made with the work of many others.
- **Website.** Sidegrid on the web.

<!-- end -->
