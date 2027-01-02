# Touch on a display

Most touchscreens work without any set-up: Windows, or the tablet that the display is on, handles the finger. When touching a display does nothing, Sidegrid finds out why, one step at a time.

## Set it up

1. Open the display, so its page is shown on the panel.
2. Select the display under [Screens](studio:screens), then **Set up touch** on the right. For a new display, the button is at the top.
3. Follow the instructions on the panel. Studio shows the same.

You can close setup at any time and resume, as long as the touchscreen stays plugged in. **Back** returns to the previous step, as far as **Test touch**.

Only one Studio window can set up a display at a time. A second one says so, and takes over only when you select **Continue here**.

| Step | What happens |
| --- | --- |
| Test touch | Touch a circle. If it registers, no setup is needed. Otherwise select **Nothing happens** |
| Select touchscreen | Only when it isn't clear which one it is. Unplug its USB cable briefly: the one that disappears from the list is it. Plug it in again and choose it |
| Driver | Only while Windows manages the touchscreen. See below |
| Touch two circles | Shows whether the touchscreen is turned or mirrored |
| Touch four circles | Calibrates where touches land. **Skip calibration** goes on without |
| Try it | Press a button on the panel |

With several touchscreens, Sidegrid reads all of them at once until you touch the circle. It goes on with the one you touched, and lets the others go. A touchscreen that another display has is never among them.

When the display isn't open, the set-up says so, with a button that opens it: **Another monitor** for a window, and **In Rust Panel** for a page.

## All touchscreens in one place

[Settings › Touch](settings:touch) lists USB touchscreens, ports, IDs, drivers and assigned displays, including displays with disconnected touchscreens. Set up a device, remove its assignment or [restore the Windows driver](#restore-the-windows-driver).

Turn off **Read touchscreens over USB** to pause USB touch on all displays without warnings. Settings stay saved. Turn it back on to resume automatically.

## Manual adjustment

To adjust the orientation yourself, select the display and open **Manual adjustment** under **Touch** on the right. It is available once the display has a touchscreen that Sidegrid reads.

- **Rotation**, **Mirror horizontally** and **Mirror vertically** apply at once. A change clears calibration. **Undo** restores it until you leave.
- **Four-point calibration only** repeats the four circles and skips the other steps. The old calibration stays until the last step. The result shows the fit in px: smaller is better.
- **Clear calibration** keeps only rotation and mirroring.

## Use the touchscreen of another display

One display can use each touchscreen. In **Select touchscreen**, choose **Reassign** to transfer it. Touch pauses on the original display during setup. Finish to transfer it or close setup to return it.

## Take it off a display

Select the display, then **Remove touch setup** and confirm. This removes the assignment but keeps the driver. Windows still won't receive touches. To use touch in Windows, [restore the Windows driver](#restore-the-windows-driver).

## In Rust Panel

Turn on **Interactive** for the panel that shows the display. Without it no touch gets to the page, whatever else is set up.

## When a touch lands on another monitor

Then Windows handles the touchscreen, and only has the wrong monitor for it. It needs no other driver. In Windows, search for **Calibrate the screen for pen or touch input**, open it, press **Setup**, and follow what the screens say.

## When Windows opens something at the edge

On a touchscreen that Windows manages, a swipe from the left edge opens the widgets of Windows 11, and one from the right edge its notifications, also over a display. To stop that, open Windows **Settings** › **Bluetooth & devices** › **Touch** › **Touch screen edge gestures** and turn off both edges. If your version doesn't have it, install the updates of Windows, or start your swipes a little away from the edge.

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

## Touch on web pages

You can tap, scroll and use two fingers in a [web page on a card](own-widgets.md#a-web-page-in-it), also when Sidegrid reads the touchscreen over USB. For USB touch, the display must be a Sidegrid window (**Screens › Add a display › Monitor on this PC**). In a browser or Rust Panel, web pages don't get USB touch. The rest of the display works there.

Some touches on a web page stay with Sidegrid:

- Gestures with three fingers.
- A swipe from an edge that has a pinned item to swipe in.
- The first tap on a dimmed display, which only wakes it.
- A tap or a hold on the lock or the paused rules at the bottom right.

Swipes with one or two fingers on a web page are for that page and don't turn the page of your screen. Start beside the web page to turn it. If the web page fills the display, see [Swipe and tap](displays.md#swipe-and-tap).

What you set for the card itself under **Tap, hold and swipe** doesn't run when you touch the web page, as with a mouse. Only a tap on the lock or the paused rules still runs it. The web page gets the touch.

If an alert appears on the web page while you touch it, or the display dims or changes page, the touch ends without pressing anything.

If the display says that web pages don't respond to touch, restart Sidegrid. If that doesn't help, use a mouse there, or [restore the Windows driver](#restore-the-windows-driver).

## When another device got the driver

- If an input device such as a keyboard or mouse gets the driver during setup, use the recovery button to restore Windows control. You can reopen setup later. If the mouse stops working, press `Tab` to reach the button and `Enter` to activate it.
- For other devices or changes made outside setup, open Windows **Device Manager** › **Universal Serial Bus devices**. Check the affected device, choose **Uninstall device** and select the option to remove its driver. Disconnect and reconnect the device.

## Restore the Windows driver

Select the display and choose **Restore Windows driver**. For unassigned devices, use [Settings › Touch](settings:touch). Sidegrid offers this only for previously identified or configured touchscreens because other WinUSB devices can look identical. Use the desktop app.

1. Windows asks whether **Windows PowerShell** may make changes. That is this: answer **Yes**.
2. The drivers that Zadig made for this one touchscreen go, and so does the certificate for them. Nothing else on the PC is changed: a driver by somebody else, or one that is for other devices too, is left, and you are told.
3. Windows gives it its own driver again, and Sidegrid looks whether that is so. Only then does the display lose the touchscreen. A touch then moves the mouse pointer, and takes the focus from a game.

Driver changes usually finish in a minute. Sidegrid stops waiting after three minutes, but Windows may still be working. Restart if prompted, then select **Remove touch setup**.

If you answer **No**, nothing changes and Sidegrid keeps reading the touchscreen. Select **Retry** when you want to restore the driver.

With two touchscreens of the same kind, unplug the other one first: Windows has one driver for both.

### Before you uninstall Sidegrid

Restore the Windows driver first. Uninstalling Sidegrid leaves the driver as it is, and Windows won't receive touches from that touchscreen. The uninstaller reminds you as long as a touchscreen that Sidegrid knows has it.

If Sidegrid is already gone:

1. Open Windows **Device Manager** › **Universal Serial Bus devices** and find the touchscreen.
2. Choose **Uninstall device** and select the option to remove its driver.
3. Unplug the USB cable and plug it in again.

## When it stops working

In [Screens](studio:screens), select the touch status under the name of the display for details. If the touchscreen disconnects or stops responding, a warning also appears at the bottom right of the display after a short delay.

- **USB touch disabled**: turn on **Read touchscreens over USB** in [Settings › Touch](settings:touch).
- **Touchscreen not found** shows how long the device has been disconnected. Reconnect its USB cable. If you switched ports, confirm **Use this device** to keep settings. Setup records the USB ID. For older setups, open Screens while touch works to record it. For identical devices, use the original port or repeat setup.
- **Another touchscreen is plugged in there**: it isn't the one that was set up, so Sidegrid doesn't read it. Select **Set up touch**. The old setup stays until you finish, even if it belongs to another display.
- **Touchscreen can't be read**: another app is using it. Close that app, then unplug the USB cable and plug it in again.
- **Incomplete WinUSB setup**: repeat the Zadig steps and choose the one with "(Composite Parent)".
- **Windows manages this touchscreen**: a Windows update can restore its own driver. Select **Recalibrate**, and repeat the Zadig step.
- **Touches land beside the finger**: select **Recalibrate**. Your settings stay until you finish.
- **It works on one page and not on the other**: when a display is open twice, only the page that was opened last has the touchscreen.
- **The display is on another device**, such as a tablet: a touchscreen over USB works only for a display on the PC that runs Sidegrid. The set-up says so.

If taps register as swipes, check the touch diagnostics under [More](displays.md#more). For USB touch, the delay is measured in milliseconds relative to the fastest recorded touch. Frequent delays can mean the PC is busy. See [Swipe and tap](displays.md#swipe-and-tap).
