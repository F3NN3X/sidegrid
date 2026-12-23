# Start, the tray and when something is wrong

Sidegrid runs in the tray beside the clock of Windows, so your displays go on when the studio is closed.

## Behind a proxy

Sidegrid's own requests don't go through a proxy, except looking for updates, and reading a sensor program at another address than `127.0.0.1` or `localhost`, when the environment names one.

## Start with Windows

In [Settings › Start](settings:start), switch on **Start with Windows**. It starts in the tray. There you can also choose whether the studio opens and whether Sidegrid stays when the last window closes.

## The tray

Click the icon to open the studio. The right button gives **Open**, **Displays**, **Settings** and **Quit**. Hold the mouse on the icon: it says when something is wrong.

## Sidegrid can't start

A page of its own opens and says what is wrong and what helps. It can **Try again**, take **another port**, take another address for the sensor program, or use the last good settings. It can also show the log and your folder, and **Reset everything** when nothing else helps. What you don't see is under **More**.

## A widget shows nothing

See [When a widget shows nothing](shows-nothing.md).

## The log and the report

In [Settings › Troubleshoot](settings:trouble):

- **The log** is what Sidegrid wrote down. To find a fault, switch on **Write more in the log**, do what goes wrong once more, and read it.
- **Make the report** puts together what helps somebody to help you, without names, addresses or keys. You see all of it, then **Copy** or **Save** it. Sidegrid sends it to nobody.
- **Report it on GitHub** opens a page where you say what you did and saw. Everybody can read it there.

There can be names and addresses of yours in the log: look before you give it to anybody.

## Report a fault

1. In [Settings › Troubleshoot](settings:trouble), press **Make the report**, and **Copy** it.
2. Press **Report it on GitHub**. You need an account there.
3. Say what you did, what you expected and what you saw instead, and paste the report under it.

Everybody can read what you write there, so leave out names, addresses and keys, also in pictures of your screen.

## A hole in the security

If you find a way to reach, read or change what one shouldn't, don't write it where everybody can read it. Report it privately: open the [security page of Sidegrid on GitHub](https://github.com/F3NN3X/sidegrid/security), and press **Report a vulnerability**.
