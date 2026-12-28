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

[Settings › Touch](settings:touch) lists USB touchscreens, ports, IDs, drivers and assigned displays, including displays with disconnected touchscreens. Set up a device, remove its assignment or [restore the Windows driver](#give-it-back-to-windows).

Turn off **Read touchscreens over USB** to pause USB touch on all displays without warnings. Settings stay saved. Turn it back on to resume automatically.

## By hand

When you know better than the circles how the touchscreen lies, press the display, and open **By hand** under **Touch** on the right. It is there once a display has a touchscreen that Sidegrid reads.

- **Turned**, **Left and right are swapped** and **Top and bottom are swapped** count at once. The four circles were touched as it lay before, so a change here forgets them. **Undo** brings them back, until you go elsewhere.
- **Only the four circles** has you touch those again, and leaves out the other steps. What you had stays until the last step is done. At the end it says to how many px the four touches fit each other: a small number is good.
- **Forget the four circles** leaves only how it is turned and swapped.

## Use the touchscreen of another display

One display can use each touchscreen. In **Select touchscreen**, choose **Reassign** to transfer it. Touch pauses on the original display during setup. Finish to transfer it or close setup to return it.

## Take it off a display

Select the display, then **Remove touch setup** and confirm. This removes the assignment but keeps the driver. Windows still won't receive touches. To use touch in Windows, [restore the Windows driver](#give-it-back-to-windows).

## In Rust Panel

Turn on **Interactive** for the panel that shows the display. Without it no touch gets to the page, whatever else is set up.

## When a touch lands on another monitor

Then Windows handles the touchscreen, and only has the wrong monitor for it. It needs no other driver. In Windows, search for **Calibrate the screen for pen or touch input**, open it, press **Setup**, and follow what the screens say.

## Its driver

Sidegrid can read USB touch directly if Windows misses taps or shifts focus away from a game. This experimental option has been tested with one manufacturer. Connect the touchscreen to this PC with a USB cable as well as its video cable.

For that the touchscreen needs the driver **WinUSB**. Sidegrid installs no driver. You do it once for each touchscreen, with the free program Zadig:

1. Get Zadig from [zadig.akeo.ie](https://zadig.akeo.ie/), and start it. Windows asks whether it may make changes: answer **Yes**.
2. In its menu **Options**, turn on **List All Devices**.
3. Choose the device whose **USB ID** is the one that the set-up shows, such as `222A 0001`. The name can be another one, and the ID can't.
4. Right of the green arrow, choose **WinUSB**.
5. Look at the **USB ID** once more, and press **Replace Driver**.

The set-up goes on by itself once the touchscreen is ready.

If Zadig lists the same ID several times, check whether setup identifies a composite device. Under **Options**, clear **Ignore Hubs or Composite Parents**. Select **(Composite Parent)**. Windows will also lose access to its pen and buttons. Sidegrid cannot use an individual interface. If you selected an interface, repeat setup with the composite parent.

> [!WARNING]
> Choose no other device. A keyboard or a mouse that gets this driver stops working at once.

## When another device got the driver

- If an input device such as a keyboard or mouse gets the driver during setup, use the recovery button to restore Windows control. You can reopen setup later. If the mouse stops working, press `Tab` to reach the button and `Enter` to activate it.
- For other devices or changes made outside setup, open Windows **Device Manager** › **Universal Serial Bus devices**. Check the affected device, choose **Uninstall device** and select the option to remove its driver. Disconnect and reconnect the device.

## Give it back to Windows

Select the display and choose **Restore Windows driver**. For unassigned devices, use [Settings › Touch](settings:touch). Sidegrid offers this only for previously identified or configured touchscreens because other WinUSB devices can look identical. Use the desktop app.

1. Windows asks whether **Windows PowerShell** may make changes. That is this: answer **Yes**.
2. The drivers that Zadig made for this one touchscreen go, and so does the certificate for them. Nothing else on the PC is changed: a driver by somebody else, or one that is for other devices too, is left, and you are told.
3. Windows gives it its own driver again, and Sidegrid looks whether that is so. Only then does the display lose the touchscreen. A touch then moves the mouse pointer, and takes the focus from a game.

Driver changes usually finish in a minute. Sidegrid stops waiting after three minutes, but Windows may still be working. Restart if prompted, then select **Remove touch setup**.

If you answer **No**, nothing is changed, and Sidegrid goes on reading the touchscreen. Press **Ask again** when you want it after all.

With two touchscreens of the same kind, unplug the other one first: Windows has one driver for both.

## When it stops working

In [Screens](studio:screens), select the touch status on a display card for details. If the touchscreen disconnects or stops responding, a warning also appears at the bottom right of the display after a short delay.

- **Reading touchscreens over USB is off**: turn it on in [Settings › Touch](settings:touch).
- **Touchscreen not found** shows how long the device has been disconnected. Reconnect its USB cable. If you switched ports, confirm **Use this device** to keep settings. Setup records the USB ID. For older setups, open Screens while touch works to record it. For identical devices, use the original port or repeat setup.
- **Another touchscreen is plugged in there**: it isn't the one that was set up, so Sidegrid doesn't read it. Press **Set up touch**. What was set up for the old one stays until you are through, also when that belongs to another display.
- **The touchscreen can't be opened**: another program reads it. Close that one, and unplug the USB cable and plug it in again. Only one can have it at a time.
- **Only a part of the touchscreen has the driver WinUSB**: do the steps with Zadig once more, and choose the one with "(Composite Parent)" behind its name.
- **Windows has the touchscreen**: an update of Windows can put its own driver back. Press **Set it right again**, and do the step with Zadig once more.
- **Touches land beside the finger**: press **Set it right again**. What was set stays until you are through.
- **It works on one page and not on the other**: when a display is open twice, only the page that was opened last has the touchscreen.
- **The display is on another device**, such as a tablet: a touchscreen over USB works only for a display on the PC that runs Sidegrid. The set-up says so.

If taps register as swipes, check the touch diagnostics under [More](displays.md#more). For USB touch, the delay is measured in milliseconds relative to the fastest recorded touch. Frequent delays can mean the PC is busy. See [Swipe and tap](displays.md#swipe-and-tap).
