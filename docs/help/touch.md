# Touch on a display

Most touchscreens work without any set-up: Windows, or the tablet that the display is on, handles the finger. When touching a display does nothing, Sidegrid finds out why, one step at a time.

## Set it up

1. Open the display, so its page is shown on the panel.
2. Press the display under [Screens](studio:screens), and then **Set up touch** on the right. For a display you just added, the button is at the top there.
3. Do what the panel says. The studio says the same in the same words.

You can close the set-up at any time. It goes on where you were, as long as the touchscreen is plugged in. **Back** goes to the question before, as far as "Does it work already?".

Only one window of the studio sets up a display at a time. A second one says so, and does it only when you press **Go on here**.

| Step | What happens |
| --- | --- |
| Does it work already? | You touch a circle. When that gets through, there is nothing to set up. Otherwise press **Nothing happens** |
| Which touchscreen | Only when it isn't clear which one it is. Unplug the USB cable of the touchscreen for a moment: the one that goes from the list is it. Plug it in again, and choose it |
| Its driver | Only while Windows has the touchscreen. See below |
| Touch two circles | Shows whether the touchscreen is turned or mirrored |
| Touch four circles | Shows exactly where a touch is. **Without these circles** goes on without them |
| Try it | You press a button on the panel |

With several touchscreens, Sidegrid reads all of them at once until you touch the circle. It goes on with the one you touched, and lets the others go. A touchscreen that another display has is never among them.

When the display isn't open, the set-up says so, with a button that opens it: **Another monitor** for a window, and **In Rust Panel** for a page.

## All touchscreens in one place

[Settings › Touch](settings:touch) lists every touchscreen that is plugged in to this PC over USB: its USB ID, its socket, who handles it and which display has it. From there you set one up, take it off a display, or [give it back to Windows](#give-it-back-to-windows). A display whose touchscreen isn't plugged in is in the list too.

**Read touchscreens over USB** is the switch for all of them. Turn it off when one makes trouble: Sidegrid lets every touchscreen go at once, and the displays wait without a warning. What you set up stays, and when you turn it on again everything goes on by itself.

## By hand

When you know better than the circles how the touchscreen lies, press the display, and open **By hand** under **Touch** on the right. It is there once a display has a touchscreen that Sidegrid reads.

- **Turned**, **Left and right are swapped** and **Top and bottom are swapped** count at once. The four circles were touched as it lay before, so a change here forgets them. **Undo** brings them back, until you go elsewhere.
- **Only the four circles** has you touch those again, and leaves out the other steps. What you had stays until the last step is done. At the end it says to how many px the four touches fit each other: a small number is good.
- **Forget the four circles** leaves only how it is turned and swapped.

## Use the touchscreen of another display

A touchscreen belongs to one display. The step **Which touchscreen** lists those of other displays too, with whose they are. Press **Take it over** to use one here. The other display doesn't hear it while you set it up, and loses it only when the last step is done. If you close the set-up before that, the other display goes on with it.

## Take it off a display

Press the display, and then **Take it off this display** on the right. It asks first. What was set up goes, and the touchscreen keeps its driver: another display can have it then, and Windows still hears no touch on it. If Windows is to have it, [give it back](#give-it-back-to-windows) instead.

## In Rust Panel

Turn on **Interactive** for the panel that shows the display. Without it no touch gets to the page, whatever else is set up.

## When a touch lands on another monitor

Then Windows handles the touchscreen, and only has the wrong monitor for it. It needs no other driver. In Windows, search for **Calibrate the screen for pen or touch input**, open it, press **Setup**, and follow what the screens say.

## Its driver

Some panels do nothing with Windows' own driver, or take the focus from your game with each touch. Sidegrid can read such a touchscreen over USB itself. This is experimental: it was tried with one make so far. The panel needs a USB cable to this PC beside the one for its picture.

For that the touchscreen needs the driver **WinUSB**. Sidegrid installs no driver. You do it once for each touchscreen, with the free program Zadig:

1. Get Zadig from [zadig.akeo.ie](https://zadig.akeo.ie/), and start it. Windows asks whether it may make changes: answer **Yes**.
2. In its menu **Options**, turn on **List All Devices**.
3. Choose the device whose **USB ID** is the one that the set-up shows, such as `222A 0001`. The name can be another one, and the ID can't.
4. Right of the green arrow, choose **WinUSB**.
5. Look at the **USB ID** once more, and press **Replace Driver**.

The set-up goes on by itself once the touchscreen is ready.

Many touchscreens are several devices in one, and Zadig then lists the same ID more than once. The set-up sees that and says so in its steps. For such a one, turn **off** **Ignore Hubs or Composite Parents** in the menu **Options** too, and choose the one with "(Composite Parent)" behind its name. All else that the device does in Windows, such as its pen or its keys, then stops too. Choose none with "(Interface 0)" and so on: Sidegrid can't read a single part. If a part got the driver by mistake, do the steps once more with the right one.

> [!WARNING]
> Choose no other device. A keyboard or a mouse that gets this driver stops working at once.

## When another device got the driver

- The set-up notices a keyboard, a mouse or another device for input that gets the driver while it asks for it, and has a button there that gives the device back to Windows. It still knows that when you closed it in between. If the mouse is the one that is gone, get to the button with `Tab` and press it with `Enter`.
- It notices no other kind of device, and none that got the driver at another time. For those open the **Device Manager** of Windows. Find the device under **Universal Serial Bus devices**, open its menu, and choose **Uninstall device**. Turn on the box that removes its driver too. Then unplug the device and plug it in again.

## Give it back to Windows

Press the display, and then **Give it back to Windows** on the right. In [Settings › Touch](settings:touch) you can do it for one that no display has too. That button is only at a device that Windows named as a touchscreen before, or that a display was set up with: with the driver WinUSB another device looks the same. This works only in the Sidegrid app, and not in a browser.

1. Windows asks whether **Windows PowerShell** may make changes. That is this: answer **Yes**.
2. The drivers that Zadig made for this one touchscreen go, and so does the certificate for them. Nothing else on the PC is changed: a driver by somebody else, or one that is for other devices too, is left, and you are told.
3. Windows gives it its own driver again, and Sidegrid looks whether that is so. Only then does the display lose the touchscreen. A touch then moves the mouse pointer, and takes the focus from a game.

It takes up to a minute. After three minutes nobody waits any more, but Windows goes on with it. When the PC has to be restarted for it, do that, and then press **Take it off this display**.

If you answer **No**, nothing is changed, and Sidegrid goes on reading the touchscreen. Press **Ask again** when you want it after all.

With two touchscreens of the same kind, unplug the other one first: Windows has one driver for both.

## When it stops working

The card of the display under [Screens](studio:screens) says how its touch is: **Touch works**, or in colour what is wrong. Press that, and you are at **Touch** in its details, where it says more. When its touchscreen is gone or can't be read, the display itself says so too, at the bottom right, after some seconds.

- **Reading touchscreens over USB is off**: turn it on in [Settings › Touch](settings:touch).
- **Touchscreen not found**, with the time since when: plug its USB cable in again. When it is in another socket now, Sidegrid sees one like it there and asks: press **It is this one**, and all that was set up stays. It knows the touchscreen by its USB ID, which it writes down during the set-up. For one that was set up before Sidegrid did that, it does so when Screens is open while the touchscreen works. With two of the same kind it can't tell which it is. Then use the same socket as before, or set it up anew.
- **Another touchscreen is plugged in there**: it isn't the one that was set up, so Sidegrid doesn't read it. Press **Set up touch**. What was set up for the old one stays until you are through, also when that belongs to another display.
- **The touchscreen can't be opened**: another program reads it. Close that one, and unplug the USB cable and plug it in again. Only one can have it at a time.
- **Only a part of the touchscreen has the driver WinUSB**: do the steps with Zadig once more, and choose the one with "(Composite Parent)" behind its name.
- **Windows has the touchscreen**: an update of Windows can put its own driver back. Press **Set it right again**, and do the step with Zadig once more.
- **Touches land beside the finger**: press **Set it right again**. What was set stays until you are through.
- **It works on one page and not on the other**: when a display is open twice, only the page that was opened last has the touchscreen.
- **The display is on another device**, such as a tablet: a touchscreen over USB works only for a display on the PC that runs Sidegrid. The set-up says so.

When touches come, but a tap is taken for a swipe, look under **More** at the display: see [Displays](displays.md#more). **Show how a touch was read** there says what each one was. For a touchscreen that Sidegrid reads itself it also says how many ms later it came than the fastest one so far: when that is often much, the PC is busy. What each finger does is under [Swipe and tap](displays.md#swipe-and-tap).
