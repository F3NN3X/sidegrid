# Touch on a display

Most touchscreens work without any set-up: Windows, or the tablet that the display is on, handles the finger. When touching a display does nothing, Sidegrid finds out why, one step at a time.

## Set it up

1. Open the display, so its page is shown on the panel.
2. Press the display under [Screens](studio:screens), and then **Set up touch** on the right.
3. Do what the panel says. The studio says the same in the same words.

You can close the set-up at any time. It goes on where you were, as long as the touchscreen is plugged in. **Back** goes to the question before, as far as "Does it work already?".

Only one window of the studio sets up a display at a time. A second one says so, and does it only when you press **Go on here**.

| Step | What happens |
| --- | --- |
| Does it work already? | You touch a circle. When that gets through, there is nothing to set up. Otherwise press **Nothing happens** |
| Which touchscreen | Only when it isn't clear which one it is. Unplug the USB cable of the touchscreen for a moment: the one that goes from the list is it. Plug it in again, and choose it |
| Its driver | Only while Windows has the touchscreen. See below |
| Touch two circles | Shows whether the touchscreen is turned or mirrored |
| Touch four circles | Shows exactly where a touch is |
| Try it | You press a button on the panel |

With several touchscreens, each is read for some seconds. Touch the circle every few seconds until it moves on.

## In InfoPanel or Rust Panel

Turn on **Interactive** for the profile that shows the display. Without it no touch gets to the page, whatever else is set up.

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

If Zadig lists this ID more than once, with "(Interface 0)" and so on behind the name, choose none of those: Sidegrid can't read a single part. In the menu **Options**, turn off **Ignore Hubs or Composite Parents**, and choose the one with this ID and "(Composite Parent)" behind the name. All else that the device does in Windows, such as its pen or its keys, then stops too. If a part has the driver already, the set-up says so, and gives it back first.

> [!WARNING]
> Choose no other device. A keyboard or a mouse that gets this driver stops working at once.

## When another device got the driver

- The set-up notices a keyboard, a mouse or another device for input that gets the driver while it asks for it, and has a button there that gives the device back to Windows. It still knows that when you closed it in between. If the mouse is the one that is gone, get to the button with `Tab` and press it with `Enter`.
- It notices no other kind of device, and none that got the driver at another time. For those open the **Device Manager** of Windows. Find the device under **Universal Serial Bus devices**, open its menu, and choose **Uninstall device**. Turn on the box that removes its driver too. Then unplug the device and plug it in again.

## Give it back to Windows

Press the display, and then **Give it back to Windows** on the right. This works only in the Sidegrid app, and not in a browser.

1. Windows asks whether **Windows PowerShell** may make changes. That is this: answer **Yes**.
2. The drivers that Zadig made for this one touchscreen go, and so does the certificate for them. Nothing else on the PC is changed: a driver by somebody else, or one that is for other devices too, is left, and you are told.
3. Windows gives it its own driver again, and Sidegrid looks whether that is so. Only then does the display lose the touchscreen. A touch then moves the mouse pointer, and takes the focus from a game.

It takes up to a minute. After three minutes nobody waits any more, but Windows goes on with it. When the PC has to be restarted for it, do that, and then press **Take it off this display**.

If you answer **No**, nothing is changed, and Sidegrid goes on reading the touchscreen. Press **Ask again** when you want it after all.

With two touchscreens of the same kind, unplug the other one first: Windows has one driver for both.

## When it stops working

What is wrong stands at the display, under **Touch**:

- **Touchscreen not found**: plug its USB cable in again, in the same socket. In another socket it is another touchscreen for Sidegrid: press **Take it off this display**, and set it up anew.
- **The touchscreen can't be opened**: another program reads it. Close that one, and unplug the USB cable and plug it in again. Only one can have it at a time.
- **Only a part of the touchscreen has the driver WinUSB**: give it back to Windows, and do the step with Zadig once more, for the whole device.
- **Windows has the touchscreen**: an update of Windows can put its own driver back. Press **Set it right again**, and do the step with Zadig once more.
- **Touches land beside the finger**: press **Set it right again**. What was set stays until you are through.
- **It works on one page and not on the other**: when a display is open twice, only the page that was opened last has the touchscreen.
- **It works on another device only**: a touchscreen over USB works for a display on the PC that runs Sidegrid.

When touches come, but a tap is taken for a swipe, look under **More** at the display: see [Displays](displays.md#more). What each finger does is under [Swipe and tap](displays.md#swipe-and-tap).
