# Remotes

A remote controls displays from another device or program, such as a Stream Deck, phone app or script.

> [!NOTE]
> The Stream Deck plugin for Sidegrid is called [Themely](https://github.com/F3NN3X/themely-streamdeck). It is published together with the first version that is no beta. There is no app for a phone. Any other remote is a program that somebody has written for Sidegrid. How to write one is in [Making a remote](https://github.com/F3NN3X/sidegrid/blob/main/docs/formats/guide-remotes.md).

If you want it the other way round, and press the keys of your Stream Deck on a display, see [Programs you can control](programs.md).

## Let one in

1. Start the remote to get a six-letter code. It expires after ten minutes. The Themely plugin for Stream Deck is planned for the first stable release. Add a Themely key and select **Get a code** in its settings.
2. Under [Screens](studio:screens), press **Connect a Stream Deck or another remote**. It is below your screens, beside **Remotes**. Your displays and screens stay as they are.
3. Type the code.
4. Name the remote, choose whether it [can read values](#let-it-read-values) and select **Pair**.

It is now under **Remotes**, below your screens. There you also see whether it is connected.

A remote on another device, such as a phone, can only connect when **Let other devices connect** is on: see [On a tablet or another device](displays.md#on-a-tablet-or-another-device).

## What it may do

- Turn the page, open one, and lock it.
- Show another screen on a display.
- Change the brightness, and show or hide the [island](island.md).
- Have a display load its page again.
- Mute your [alerts](alerts.md), try one out, and say that you have seen them.

For that it is told what your displays, pages, screens and alerts are called, what each display shows, and how many alerts and coding agents wait.

## Let it read values

A key of a Stream Deck can show a temperature, or whether something is on. For that, switch on **May read values** beside the remote, under **Remotes**, or when you let it in. It is off until you do.

It can then read every value there is but the private ones, such as your appointments, your chat, your alerts, the program in front and what coding agents do. Of a package, the values that the package says are private are left out.

> [!WARNING]
> What a remote reads goes over your network unencrypted when it is on another PC. Others in that network can read it.

Switch it off again, and the remote reads nothing more from that moment on.

## What it can't do

It reads no private value, no text of an alert, and nothing that a coding agent asks. It answers no agent, starts no program, and changes nothing you have made.

## Send it away

Under **Remotes**, select **Unpair** to revoke the remote's key. Pair again with a new code to restore access.
