# Displays

A display is whatever shows a screen: a monitor of this PC, a page in Rust Panel, or a browser, also one on a tablet or an old phone. Press **Add a display** under [Screens](studio:screens), and choose where it is. If you have no screen yet, [make one](first-screen.md) first.

## On a monitor of this PC

1. Press **Add a display**, then **On a monitor of this PC**.
2. Choose the monitor. In the Sidegrid app, **Show the numbers** shows on each one for a moment which it is.
3. Press **Open it there**.
4. If a finger on it does nothing, press **Set up touch** at the top of its details. See [Touch on a display](touch.md).

Sidegrid opens a window of its own that fills the monitor. It needs no code and no browser. It lies over the taskbar and under the programs you open there, and it never takes the focus from a game.

The window is back after a restart, and when the monitor was off or unplugged. When it doesn't come back:

- **The cable is in another socket.** For Windows that is another monitor. Press the display, then **Another monitor**, and choose it again.
- **There is another monitor in its place.** See [below](#another-monitor-in-its-place).
- **Windows shows the same picture on two monitors.** The window would cover both, so it stays away. Choose **Extend these displays** in Windows.

On the monitor that the studio is on, the window opens behind the studio. When the window covers the studio all the same, press the Windows key and start Sidegrid again: that brings the studio to the front.

### Another monitor in its place

When the monitor of a display is gone and there is a new one that no display has, Sidegrid asks under [Screens](studio:screens) whether that is in its place. It asks after about a minute, and only in the studio. Press **Use it for** with the display's name, and the display goes there with its screen and all its settings. Press **No, it is another one**, and you aren't asked about these two again.

Sidegrid doesn't ask about your main monitor, about one that it saw on beside the old one before, while there are several new ones, or over Remote Desktop. You can always do it yourself: press the display, then **Another monitor**.

If you added the new monitor as a display of its own already, choose it for the old display with **Another monitor** all the same. The other display leaves the monitor to it, with the touch that was set up there. It stays in the list without a monitor, and you can remove it.

After that you are asked about what was made for the old monitor:

- The screen has another shape: **Change its size…** shows how each page will look before you change it.
- Touch was set up for the old one: **Set up touch** begins anew.

**Not now** leaves it as it is. Both can be done later, in the details of the screen and of the display.

## In Rust Panel

1. Press **Add a display**, then **In Rust Panel**.
2. Type a name, and press **Make the address**.
3. Press **Copy**. The address is shown only this once.
4. In the settings of Rust Panel, press **Add panel**, and paste the address.
5. Turn on **Interactive** there, so touches get to the page.

If you lose the address, press the display, and then **In Rust Panel**. You get another one, and the one before is over.

### When a monitor shows Sidegrid twice

A monitor can have a window of Sidegrid and a panel of Rust Panel with another of your displays at the same time. One lies over the other. What is hidden costs power for nothing, and a touch that Sidegrid [reads over USB](touch.md) gets to only one of them, which can be the hidden one. [Screens](studio:screens) says so within some seconds, with the names of both. Keep one:

- **Rust Panel**: press **Close the window of** with the display's name. The display stays in the list with its settings and its touchscreen. To have that for the one in Rust Panel, set up touch there, and take it over.
- **The window**: open the settings of Rust Panel, choose the panel on the left, and turn off **Show this panel**.

If you want both, press **It is meant so**. It isn't said again for these two on this monitor.

To see it, Sidegrid reads the settings of Rust Panel on this PC while Screens is open. It takes from them only which address is on which monitor, and never changes them. It says nothing of a floating panel, or of one whose address has no key in it.

### Show a display with the other program

A display that Sidegrid shows in a window of its own can be shown by Rust Panel in its place, and the other way round. Both have to run on this PC, and Rust Panel has to be new enough: then it lists your displays under **Shown by Sidegrid**. You need no code and no address.

- **To Rust Panel**: open the settings of Rust Panel, choose the display under **Shown by Sidegrid**, and press **Show it with Rust Panel instead**.
- **To Sidegrid**: press the display under [Screens](studio:screens), and then **Show it with Sidegrid instead** under **Where it is**. The same button is in the settings of Rust Panel.

The one that shows it closes first, and then the other opens, so there are never two. The display keeps its screen and all its settings. Sidegrid's window always fills the monitor. So when the panel in Rust Panel is smaller or floating, turn off **Show this panel** there, and choose the monitor with **On a monitor of this PC**.

When you add a display on a monitor where Rust Panel shows one of your displays already, Sidegrid says so before it opens anything.

When Rust Panel is closed, nothing shows that display. Its card says **Not open in Rust Panel** then. Press the card, and under **Where it is** press **Show it with Sidegrid**: its window is back on the same monitor.

## In a browser

1. Press **Add a display**, then **A browser or another device**. It says which address to open.
2. Open that address in the browser. The page shows a code of six letters.
3. Type the code in the studio, give the display a name, choose under **What it shows** which screen it gets, and press **Let in**.
4. In the browser, press `F11`, so the page fills the monitor.
5. Make a bookmark of the page. From there it opens again without a code, also after a restart.

> [!WARNING]
> The address in the bookmark has the key of the display in it. Whoever has it sees what the display shows, so don't pass it on.

## On a tablet or another device

Another device can only connect when you allow it:

1. In [Settings › Network](settings:network), turn on **Let other devices connect**. Then press the button with those words that comes under **Port**.
2. Windows asks once whether Sidegrid may be reached. Allow it for private networks.
3. On the tablet, open the address that **Add a display** says [for a browser](#in-a-browser), with the name of this PC in place of `localhost`. It shows a code.
4. On this PC, type that code in the studio, choose which screen it gets, and press **Let in**.

What goes over your network isn't encrypted, so do this only at home.

Where your internet provider uses addresses from 100.64.x.x to 100.127.x.x on your line, other customers of the provider may get an answer too.

## Edit from another PC

Another PC can have the studio in its browser. Two switches in Settings on this PC allow it, both under Network: **Let other devices connect**, as [for a tablet](#on-a-tablet-or-another-device), and **Other PCs may edit**.

1. On this PC, press **Add a display** under [Screens](studio:screens), then **A browser or another device**.
2. Under **What it is**, choose **A PC that may edit**. It says which address to open.
3. Open that address on the other PC. It shows a code.
4. Type the code on this PC, give the other one a name, and press **Let in**.

It can change your screens, widgets, themes and library, and choose which screen a display shows. A change is on your displays at once, and what two PCs change on one page comes together.

Everything else stays on this PC: settings, connections, passwords, packages, rules, alerts and the programs that a key may start. A widget of yours with a script or a web page in it can't be changed there either, and a card with one can only be moved. A new web page or a picture from the internet is added on this PC: your library's pictures work there, and what is on a screen already stays.

What is private, such as your appointments, isn't sent: the widget shows an example there, or says **Not shown here**. It can still put such a widget on any display, and whoever sees that display can read it.

**Send away**, under **PCs that may edit** in Screens, ends it at once. So does switching off **Other PCs may edit**, for all of them. What was typed there and isn't saved yet stays in its browser, and is saved when you let it in again.

A phone or a tablet is no place to edit: the studio is made for a larger screen. The page says so there, and leads to a display instead. The same address without `/studio` does that too. A tablet can open the studio all the same, with the button on that page. The browser of some tablets says that it is one of a phone, and gets no button.

## What it shows

Press a display under [Screens](studio:screens), and choose on the right:

- **Screen**: which one it shows. You can also drag a screen onto the display. Without a choice it shows the screen under **A display without a screen of its own shows**, which stands below your displays.
- **Page**: the one that rules and touches say, or always the same. With **Rules change its page** off, no rule changes it.
- **On the display**: page dots, what is [pinned](pinned.md), the [island](island.md), the mouse pointer, the effects of the theme, and **Blur**: whether what is behind alerts, the island and see-through cards is blurred. Off takes it from all of them, also where the theme or a card has it. That helps a slow display.
- **Light**: how bright it is, and whether it dims when nobody touches it. **Move the picture a little** is for panels that burn in.

A change is on the display at once. Where there is an arrow behind a name, it puts the usual back.

## What a touch on it may do

Two things a display may do only when you switch them on for it: **Answer coding agents**, see [Coding agents](coding-agents.md#answer-from-a-display), and **Press Stream Deck keys**, see [Programs you can control](programs.md#what-may-need-your-yes).

## Which one is which

Press a display, and then **Show its name on it**: its name is there large for 4 seconds, over everything else, also when the display is dark. A touch ends it sooner, and does nothing else. **Show their names on them**, beside **Displays**, does it on all that are open. It works on a monitor, in Rust Panel, in a browser and on a tablet. It changes nothing else, and rules don't wait because of it. `Ctrl+K` finds both too.

## Swipe and tap

- One finger that swipes turns the page when **Page dots, and swipe between pages** is on. It is on for each display you add. For one you had before it is as you left it, and Edit says so when a screen on it has pages that no rail, key or rule leads to.
- Two fingers that swipe turn it on every display.
- A tap with three fingers shows at the bottom how touches are read, and hides it again, unless you choose something else for it.

## Several fingers

Two or three fingers can do something of your own on a display, whichever page it shows and wherever on it they come down. Press the display under [Screens](studio:screens), and open **More** and then **What several fingers do**. You can choose for:

- two fingers that swipe up, or down
- a tap with three fingers
- three fingers that swipe to the left, to the right, up or down

Each can do what a tap on a card can: open a page or another screen, do something, start a program or open more keys. Two fingers to the left or right always turn the page. What you leave empty does nothing.

- Put the fingers down together, and swipe quickly. What lies under them isn't pressed. On a list that scrolls, they scroll it instead. Two on a slider move that.
- What has to be held or touched twice asks first: a key for it comes up on the display.
- Nothing happens on a dark display, while touch is set up, while the display shows its name, or while keys or a question are open on it.
- To press a key of a Stream Deck this way, [**Press Stream Deck keys**](#what-a-touch-on-it-may-do) has to be on for the display.
- With a tap of three fingers used for something else, you still see how touches are read with **Show how a touch was read**, under [More](#more).
- When Windows handles the touch, three fingers can be Windows' own. Turn off **Three- and four-finger touch gestures** in the settings of Windows, under **Bluetooth & devices** › **Touch**. Some small panels hear only two fingers. Then use those with two.

There is nothing for a hold with several fingers, for two that tap or for four: a small panel mistakes these for a hand that rests on it, or for a swipe that began badly.

When a finger on it does nothing at all, see [Touch on a display](touch.md).

## When rules wait, or a page is locked

After a touch the [rules](sidegrid.md#rules) leave the page alone for a while. The display then says at the bottom right until when. Hold a finger there, and they go on at once.

A key on your screen can lock a page. Then neither a rule nor a finger turns it, and the display shows a lock at the bottom right. Hold a finger there to unlock it.

## More

What few displays need is under **More**:

- **Pictures a second, at most**: usually 60. With 30, what moves costs less and is less smooth. Videos and web pages stay as they are.
- **Gauges glide**: without it they jump to each new value, which costs the least.
- **Graphs glow**: only in themes whose graphs glow.
- **Load again every night**: between 4 and 6, once nobody has touched the display for 10 minutes.

**How fingers are read** helps when a touchscreen takes a tap for a swipe, or the other way round:

- **A tap may move**: make it more when taps do nothing because the finger slides.
- **A hold takes**: what has to be held to be sure takes 400 ms longer.
- **A swipe is this far**, and **A flick is this fast**: a fast finger swipes also when it doesn't go as far.
- **Fingers this close in time are one touch**: make it more when a swipe with two fingers doesn't turn the page, because one comes down later than the other.
- **A finger is guessed ahead by**: how far ahead of a finger the dots are drawn, for a touchscreen that Sidegrid reads over USB. It changes nothing about what a touch does.
- The three that begin with **Show** put on the display what is read of your fingers. They are for finding a fault.

## Take one away

Press the display under [Screens](studio:screens), and then **Send away** on the right. Its settings stay.

- A window on a monitor closes. To have it back, press **On a monitor of this PC**.
- Anything else shows nothing any more until you let it in again, with a new code or a new address. An old bookmark is no good then.

When it is away, the button is **Remove**: that takes away its settings too.

To change what your displays show from a phone or a Stream Deck, see [Remotes](remotes.md).
