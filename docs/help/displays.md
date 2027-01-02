# Displays

A display shows a screen on a monitor, in Rust Panel or in a browser on another device. [Create a screen](first-screen.md), then open [Screens](studio:screens) and select **Add a display**.

## Monitor on this PC

1. Select **Add a display**, then **Monitor on this PC**.
2. Choose the monitor. In the Sidegrid app, **Identify monitors** briefly shows which is which.
3. Select **Open on monitor**.
4. If touch doesn't work, select **Set up touch** at the top of its details. See [Touch on a display](touch.md).

Sidegrid opens a window of its own that fills the monitor. It needs no code and no browser. It lies over the taskbar and under the programs you open there, and it never takes the focus from a game.

The window is back after a restart, and when the monitor was off or unplugged. When it doesn't come back:

- **The cable is in another socket.** Windows treats it as another monitor. Select the display, then **Another monitor**, and choose it again.
- **There is another monitor in its place.** See [below](#another-monitor-in-its-place).
- **Windows shows the same picture on two monitors.** The window would cover both, so it stays away. Choose **Extend these displays** in Windows.

On the monitor that the studio is on, the window opens behind the studio. When the window covers the studio all the same, press the Windows key and start Sidegrid again: that brings the studio to the front.

### Another monitor in its place

If a new monitor replaces a missing one, Studio prompts you in [Screens](studio:screens) after about a minute. Select **Use it for** the display to keep its screen and settings. **Different monitor** dismisses the suggestion for this pair.

Sidegrid doesn't ask about your main monitor, a monitor it has seen beside the old one, several new monitors at once, or over Remote Desktop. You can always select the display, then **Another monitor**.

If the replacement monitor already has a display, assign it to the original display anyway. Touch settings move with the monitor. The other display remains in the list without a monitor. You can remove it.

After that you are asked about what was made for the old monitor:

- The screen has another shape: **Resize…** shows each page before you change it.
- Touch was set up for the old one: **Set up touch** begins anew.

**Not now** leaves it as it is. Both can be done later, in the details of the screen and of the display.

## In Rust Panel

1. Select **Add a display**, then **In Rust Panel**.
2. Enter a name, and select **Generate address**.
3. Select **Copy**. The address is shown only this once.
4. In Rust Panel's settings, select **Add panel** and paste the address.
5. Turn on **Interactive** there, so touches get to the page.

If you lose the address, select the display, then **In Rust Panel**. You get a new one, and the old one stops working.

### When a monitor shows Sidegrid twice

If Sidegrid and Rust Panel overlap on one monitor, both use power and the hidden display can receive [USB touch](touch.md). [Screens](studio:screens) identifies both displays. Keep one open.

- **Rust Panel**: select **Close the window of** with the display's name. The display stays in the list with its settings and touchscreen. To move touch to the Rust Panel view, run touch setup there and reassign the touchscreen.
- **The window**: open the settings of Rust Panel, choose the panel on the left, and turn off **Show this panel**.

To keep both, select **Keep both**. You aren't asked again for these two on this monitor.

To see it, Sidegrid reads the settings of Rust Panel on this PC while Screens is open. It takes from them only which address is on which monitor, and never changes them. It says nothing of a floating panel, or of one whose address has no key in it.

### Show a display with the other program

Switch between a Sidegrid window and a Rust Panel view on the same PC. A compatible Rust Panel version lists displays under **Shown by Sidegrid**. No code or address is required.

- **To Rust Panel**: open Rust Panel's settings, choose the display under **Shown by Sidegrid**, and select **Show it with Rust Panel instead**.
- **To Sidegrid**: select the display under [Screens](studio:screens), then **Switch to Sidegrid** under **Location**. Rust Panel's settings have the same button.

The current view closes first. The display keeps its screen and settings. For a small or floating panel, turn off **Show this panel** in Rust Panel and choose **Monitor on this PC** in Sidegrid.

When you add a display on a monitor where Rust Panel shows one of your displays already, Sidegrid says so before it opens anything.

When Rust Panel is closed, nothing shows that display. [Screens](studio:screens) says **Not open in Rust Panel** beside it. Select the display, then **Show it with Sidegrid** under **Location** to reopen its window on the same monitor.

## In a browser

1. Select **Add a display**, then **A browser or another device**. It shows the address to open.
2. Open that address in the browser. The page shows a code of six letters.
3. Enter the code in Studio, name the display, choose a screen under **Screen to show** and select **Pair**.
4. In the browser, press `F11`, so the page fills the monitor.
5. Make a bookmark of the page. From there it opens again without a code, also after a restart.

> [!WARNING]
> The address in the bookmark has the key of the display in it. Whoever has it sees what the display shows, so don't pass it on.

## On a tablet or another device

Another device can only connect when you allow it:

1. In [Settings › Network](settings:network), turn on **Let other devices connect**. Then select the confirmation button under **Port**.
2. Windows asks once whether Sidegrid may be reached. Allow it for private networks.
3. On the tablet, open the address that **Add a display** says [for a browser](#in-a-browser), with the name of this PC in place of `localhost`. It shows a code.
4. Enter the code in Studio on this PC, choose a screen and select **Pair**.

### Before you allow it

What goes over your network isn't encrypted, so do this only at home. You can encrypt it with [a secure connection](#a-secure-connection).

Where your internet provider uses addresses from 100.64.x.x to 100.127.x.x on your line, other customers of the provider may get an answer too.

### Awake and full screen

Select the display under [Screens](studio:screens) to find both:

- **Full screen on first tap** hides the browser's bars with the first tap after the page has loaded. If you leave full screen, it stays that way until the page loads again. Browsers on iPhone can't do it.
- **Keep device awake** keeps the screen on while the page is visible. On a tablet that opens an `http://` address, a black picture without sound plays behind the display for that. It is made for Chrome, Edge and Firefox. An iPhone or iPad does this only at an `https://` address. It isn't known whether Fire tablets do it. If the screen still goes dark, set the screen timeout in the device's own settings to never or the longest time.

If the browser can't do what you turned on, the display says so for 15 seconds.

## A secure connection

With an address that starts with `https://`, nobody in your network can read what goes to a display. **Keep device awake** also works there on an iPhone or iPad with iOS 16.4 or later. Each device first needs a certificate that Sidegrid makes on this PC.

> [!WARNING]
> A device believes whoever has a certificate that you install on it. Somebody in your network who gives you a false one can read all that the device does on the internet, also with your bank. So take the file from Studio to the device yourself, and never install a certificate that you were sent.

1. In [the same settings](settings:network), turn on **Let other devices connect**, and then **Secure connection (https)**.
2. Select **Save certificate file**.
3. Take the file to the device by cable, AirDrop, memory stick or your own email.
4. Install it there, as described below for your device.
5. Open the display on the device as before. If it was open already, reload the page. After a moment it goes to the `https://` address by itself. Make a new bookmark there.

The secure address has the name of this PC with `.local` behind it, such as `https://desk.local:3922`, or its number. The name alone doesn't work there: a certificate for one word could also be good for addresses on the internet that end in it. If your device doesn't find the `.local` name, use the number. For the same reason, a name of one word under **Other hostnames for this PC** isn't in the certificate, nor is one that many people share, such as `co.uk`. Settings lists the names that can't be in it, with the reason.

The key of the display went over the network in the open until then. To have a new one, select the display under [Screens](studio:screens), then **Unpair**, and pair it again at the `https://` address.

Addresses with `http://` go on working for every device without the certificate. In a window on this PC nothing goes over the network, so it stays as it is.

### On an iPhone or iPad

1. Open the file and allow the profile.
2. Open Settings and select **Profile Downloaded** within 8 minutes, then **Install**.
3. In Settings, go to **General**, **About**, **Certificate Trust Settings**, and turn the certificate on. Without this it doesn't count.

### On Android

1. Save the file on the device.
2. In the device's settings, search for **CA certificate** and choose the file. The names differ from maker to maker. Android asks you to set a screen lock if there is none.
3. Open the display in Chrome.

Firefox on Android doesn't use certificates that you installed.

### On Windows

1. Open the file and select **Install Certificate**.
2. Choose **Current User**, then **Place all certificates in the following store**, and browse to **Trusted Root Certification Authorities**.
3. Open the display in Edge or Chrome.

### Where it isn't known to work

Nobody has settled yet whether it works in Samsung Internet, on Amazon Fire tablets, or in Firefox on Windows. For TVs from Samsung and LG we found no way. These stay at their `http://` address. Don't choose to go on when a browser warns of the certificate: that is how somebody in between gets in.

### Get it without the file

A device can also open `/certificate` at the address of this PC, such as `http://desk:3922/certificate`. Somebody in your network could swap both the page and the file on their way. So before you trust the certificate, compare its SHA-256 fingerprint on the device with the one in Settings. The first 16 characters have to be the same. If they differ, remove the certificate from the device at once.

> [!WARNING]
> If the device doesn't show this fingerprint, don't trust the certificate. Remove it and use the file from Studio.

- **iPhone or iPad:** compare before you turn the certificate on under **Certificate Trust Settings**. Look in Settings, **General**, **VPN & Device Management**, the profile, **More Details**.
- **Android:** it shows the fingerprint only after you installed the certificate, in its details. Compare at once.
- **Windows:** its window shows another number, called thumbprint. Use the file from Studio.

### When something changes

- **Another router or network.** The certificate is only good for the names of this PC and for the networks it was in when the certificate was made. Settings says when an address or a name isn't covered. It doesn't list addresses in a network without a router, such as those of virtual machines: these are never in the certificate. Select **Make a new certificate…** and install it on each device.
- **Another hostname.** The same, after you added it to **Other hostnames for this PC**.
- **It runs out** after ten years. Settings says so 60 days before.
- **Another PC or Windows user.** A backup doesn't have the certificate. Make a new one there.
- **A device refuses it.** Look at the date and time of the device: a wrong clock makes every certificate look out of date.
- **A web page on a card stays empty.** A display at `https://` can't show pages of your network that start with `http://`. The card says so.

### Remove it again

Turn off **Secure connection (https)** and the `https://` address stops working at once: displays that use it lose their connection. But the certificate stays for the next time. **Remove certificate…** deletes it with its key. Take it off each device too:

- **iPhone or iPad:** Settings, **General**, **VPN & Device Management**, then the profile and **Remove Profile**.
- **Android:** search the device's settings for **User credentials** or **Trusted credentials**.
- **Windows:** run `certmgr.msc` and delete it under **Trusted Root Certification Authorities**, **Certificates**. Its name begins with **Sidegrid on**.

## Edit from another PC

Another PC can use Studio in its browser. Two switches under Settings › Network on this PC allow it: **Let other devices connect**, as [for a tablet](#on-a-tablet-or-another-device), and **Allow editing from other PCs**.

1. On this PC, select **Add a display** under [Screens](studio:screens), then **A browser or another device**.
2. Under **Device type**, choose **PC with editing access**. It shows the address to open.
3. Open that address on the other PC. It shows a code.
4. On this PC, enter the code, name the other PC and select **Pair**.

It can change your screens, widgets, themes and library, and choose which screen a display shows. A change is on your displays at once, and what two PCs change on one page comes together.

Only the host PC can change settings, connections, passwords, packages, rules, alerts and allowed programs. On another PC, you can move cards containing scripts or web pages but cannot edit their widgets. Add web pages and online images on the host. Library images and existing content remain available.

What is private, such as your appointments, isn't sent: the widget shows an example there, or says **Not shown here**. It can still put such a widget on any display, and whoever sees that display can read it.

Under **Paired PCs with editing access** in Screens, select **Revoke access** to stop one editor. Turn off **Allow editing from other PCs** to disconnect all editors. Unsaved changes stay in the other browser until you pair it again.

Studio works best on a large screen. Phones and tablets open a display by default. Remove `/studio` from the address to open the display directly. Tablets can also open Studio unless their browser identifies them as phones.

## What it shows

Under [Screens](studio:screens), each display has a line of its own: its name, whether it is connected, and the screen you chose for it. Choose another one there, or drag a screen onto the line. With **Default screen** it shows the **Default screen for unassigned displays**, set under your displays.

**Now** under the name is what the display shows at the moment: its page, and whether a [rule](sidegrid.md#rules) or an alert brought that, or the screen, where a remote or a button changed it for a while. For a display in a window of its own on a monitor of this PC you also see the size of that monitor.

Select a display, and choose on the right:

- **Screen**: the same choice as on its line.
- **Page**: follow rules and gestures, or always the same one. With **Rules change its page** off, rules don't change it.
- **On the display** controls page dots, [pinned items](pinned.md), the [island](island.md), pointer and theme effects. Turn off **Blur** to improve performance behind alerts, the island and translucent cards. This overrides theme and card settings.
- **Light** controls brightness and idle dimming. **Pixel shift** helps prevent burn-in.

Changes apply at once. An arrow beside a name resets it to the default.

## Touch permissions

Two things need to be enabled per display under **Touch permissions**: **Answer coding agents**, see [Coding agents](coding-agents.md#answer-from-a-display), and **Press Stream Deck keys**, see [Programs you can control](programs.md#what-may-need-your-permission).

## Which one is which

Select **Identify display** to show the name for four seconds, even on a dark display. Tap to dismiss without activating anything. **Identify displays** shows names on all open displays, including Rust Panel and browser views. Rules keep running. Find either command with `Ctrl+K`.

## Swipe and tap

- One finger that swipes turns the page when **Page dots, and swipe between pages** is on. It is on for each display you add. For one you had before it is as you left it, and Edit says so when a screen on it has pages that no rail, key or rule leads to.
- Swiping left or right with two fingers turns it on every display.
- Swipes with one or two fingers that begin on a web page are for that page. If one fills the display, use another way to change the page: put the pages on a [rail](pinned.md), or set a three-finger swipe under [Several fingers](#several-fingers). A web page in full screen covers the rail too: close full screen first.
- A tap with three fingers shows at the bottom how touches are read, and hides it again, unless you choose something else for it.

## Several fingers

Two- and three-finger gestures can run actions on a display, on any page and anywhere on it. On a web page, only those with three fingers do. Select the display under [Screens](studio:screens), and open **More**, then **Multi-finger gestures**. You can set:

- two fingers that swipe up, or down
- a tap with three fingers
- three fingers that swipe to the left, to the right, up or down

Each can do what a card tap can: open a page or screen, run an action, start a program or open more buttons. Two-finger swipes left or right change the page, except on a web page. Gestures left empty do nothing.

- Put your fingers down together and swipe quickly. Gestures don't press what is under your fingers. On a scrolling list, they scroll it, and on a slider two fingers move it.
- Actions that need a hold or double-tap ask first: a button for it appears on the display.
- Nothing happens on a dark display, while touch is set up, while the display shows its name, or while keys or a question are open on it.
- To press a key of a Stream Deck this way, [**Press Stream Deck keys**](#touch-permissions) has to be on for the display.
- If the three-finger tap does something else, you can still use **Show detected gesture**, under [More](#more).
- When Windows handles the touch, three fingers can be Windows' own. Turn off **Three- and four-finger touch gestures** in the settings of Windows, under **Bluetooth & devices** › **Touch**. Some small panels hear only two fingers. Then use those with two.

There is nothing for a hold with several fingers, for two that tap or for four: a small panel mistakes these for a hand that rests on it, or for a swipe that began badly.

When a finger on it does nothing at all, see [Touch on a display](touch.md).

## When rules wait, or a page is locked

After a touch, [rules](sidegrid.md#rules) pause. The display shows until when at the bottom right. Hold a finger there to resume.

A button on your screen can lock a page. Neither a rule nor a swipe changes it then, and the display shows a lock at the bottom right. Hold a finger there to unlock.

## More

Less common settings are under **More**:

- **Frame rate limit (fps)**: usually 60. At 30, motion uses less power and is less smooth. Videos and web pages aren't affected.
- **Smooth gauges**: without it they jump to each new value, which uses the least power. They also jump when animation effects are off in Windows, unless **Smooth movement** is on.
- **Smooth movement**: the lines of graphs are curves that slide along, about a second behind, and their scale changes gently. Gauges, bars and rings whose value changes every few seconds or faster move evenly instead of in small starts. A graph stands still while effects are calm or off, or when it covers so long that nobody would see it move. Nothing moves with **Smooth gauges** off. These graphs, gauges, bars and rings move even when animation effects are off in Windows. Small wavering goes from a curve, and what clearly stands out stays. It uses a little more power. A card can have its own choice under **Shape and style › Smooth movement** in Edit.
- **Graphs glow**: only in themes whose graphs glow.
- **Reload nightly** refreshes the display between 4 and 6 after ten minutes without touch.

**Touch detection** helps when a touchscreen registers a tap as a swipe, or the reverse:

- **Maximum tap movement**: increase it when taps do nothing because the finger slides.
- **Hold duration**: actions that must be held for certain take 400 ms longer.
- **Swipe distance** and **Flick speed**: a fast swipe counts even when it is shorter.
- **Multi-touch interval**: increase it when a two-finger swipe doesn't change the page because one finger lands later.
- **Touch prediction**: how far ahead of a finger the dots are drawn, for USB touch. It affects only visual feedback.
- The settings that begin with **Show** display touch information for troubleshooting.

## Take one away

Open [Screens](studio:screens), choose the display and select **Unpair** or **Close window**. Both keep display settings.

- A window on a monitor closes. To get it back, choose **Monitor on this PC**.
- Other displays go blank until you pair them again with a new code or address. Old bookmarks stop working.

For a disconnected display, the button is **Remove**: it also deletes its settings.

To change what your displays show from a phone or a Stream Deck, see [Remotes](remotes.md).
