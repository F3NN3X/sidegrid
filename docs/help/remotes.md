# Remotes

A remote controls displays from another device or program, such as a Stream Deck, phone app or script.

> [!NOTE]
> The Stream Deck plugin for Sidegrid is called [Themely](https://github.com/F3NN3X/themely-streamdeck/releases). There is no app for a phone. Any other remote is a program that somebody has written for Sidegrid. How to write one is in [Making a remote](https://github.com/F3NN3X/sidegrid/blob/main/docs/formats/guide-remotes.md).

To press your Stream Deck keys from a display instead, see [Programs you can control](programs.md).

## Pair one

1. Start the remote to get a six-letter code. It expires after ten minutes. For a Stream Deck, install the [Themely plugin](https://github.com/F3NN3X/themely-streamdeck/releases), add one of its keys and select **Get a code** in its settings.
2. Under [Screens](studio:screens), select **Connect a Stream Deck or another remote**, below your screens beside **Remotes**. Your displays and screens stay unchanged.
3. Enter the code.
4. Name the remote, choose whether it [can read values](#let-it-read-values) and select **Pair**.

It is now under **Remotes**, below your screens. There you also see whether it is connected.

A remote on another device, such as a phone, can only connect when **Let other devices connect** is on: see [On a tablet or another device](displays.md#on-a-tablet-or-another-device).

## What it may do

- Turn the page, open one, and lock it.
- Show another screen on a display.
- Change the brightness, and show or hide the [island](island.md).
- Have a display load its page again.
- Mute your [alerts](alerts.md), try one out, and say that you have seen them.

For that it is told what your displays, pages, screens and alerts are called, what each display shows, and how many alerts and coding agents wait. Studio says all this before you pair one, and later in **What remotes can do** under **Remotes**.

## Let it read values

A Stream Deck key can show a temperature, or whether something is on. To allow that, turn on **Allow reading values** beside the remote under **Remotes**, or when you pair it. It is off until you do.

It can then read every value there is but the private ones, such as your appointments, your chat, your alerts, the program in front and what coding agents do. Of a package, the values that the package says are private are left out. The readings of [other PCs](values.md#other-pcs-beside-this-one) are among those it can read.

> [!WARNING]
> What a remote reads goes over your network unencrypted when it is on another PC. Others in that network can read it.

Switch it off again, and the remote reads nothing more from that moment on.

## Addresses for other programs

Any program that can open a web address can be a remote. The addresses are under [Settings › Network](settings:network), with your port filled in:

| Address | What it is for |
| --- | --- |
| `/api/pair` | Ask for a code, then for the key |
| `/api/control` | Read what the displays show, and change it |
| `/api/control/live` | Hear of each change as it happens, and of values |
| `/api/control/live/{connection}/values` | Choose which values to hear of |

On this PC they begin with `http://127.0.0.1:` and the port. From another device, use the PC's name instead and turn on **Let other devices connect**. Except for pairing, each request needs the program's key. [Making a remote](https://github.com/F3NN3X/sidegrid/blob/main/docs/formats/guide-remotes.md) has examples.

## What it can't do

It reads no private value, no text of an alert, and nothing that a coding agent asks. It answers no agent, starts no program, and changes nothing you have made.

## Unpair it

Under **Remotes**, select **Unpair** to revoke the remote's key. Pair again with a new code to restore access.
