# Start, the tray and when something is wrong

By default, Sidegrid stays in the system tray when Studio closes. Change this in Settings › Start.

## Start with Windows

In [Settings › Start](settings:start), turn on **Start with Windows**. Sidegrid starts in the tray. You can also choose whether Studio opens and whether Sidegrid keeps running when the last window closes.

If Windows itself keeps Sidegrid from starting, Settings says so below the switch. Select **Open Startup apps** and turn Sidegrid on there. Sidegrid doesn't change that switch.

## The tray

Click the icon to open Studio. Right-click it for **Open Studio**, **Screens**, **Settings** and **Quit**. Hover over it to see warnings.

## Sidegrid can't start

The troubleshooting page lists fixes for the current problem. Retry, change the port or sensor address, or restore the last working settings. Open **More** for additional options, including the log and data folder. Use **Reset everything** as a last resort.

## Studio says something needs attention

When Sidegrid can't do its work as usual, for example because another program is using a file or the disk is full, a card in a corner of Studio says what happened and what you can do. The same text is at the top of [Settings](settings:start), for as long as it is true.

If Sidegrid can't use a file, it moves it out of the way and goes on. Settings then lists the file, why it was moved and where it is now. It isn't deleted. To use it again, quit Sidegrid, repair the file and put it back where it was. Delete those you don't need, and they are no longer listed.

## New versions

Sidegrid looks for a new version when it starts and once a day, and asks before it installs one. You can turn looking off. In [Settings › Updates](settings:updates), **Update channel** says which ones you get: **Stable**, or **Include betas**. Until you choose, a beta version gets betas, and a stable version gets stable ones.

A beta has `-beta` after its number, such as 2027.101.5-beta. Choosing **Stable** on a beta doesn't bring an older version back: you get the next stable one that is newer.

## A widget shows nothing

See [When a widget shows nothing](shows-nothing.md).

## The log and the report

In [Settings › Troubleshoot](settings:trouble):

- **Log** records what Sidegrid does. To find a fault, turn on **Enable detailed logging**, repeat the steps and check the log.
- Select **Create report**. Review it before choosing **Copy** or **Save**. Sidegrid doesn't send the report automatically.

The log can contain names and addresses: check it before sharing. When you reload a page in Sidegrid's own browser with its [button](own-widgets.md#reload-button), or the page crashes, the log also names the servers that a request failed at or that Sidegrid stopped, such as `accounts.google.com`. Of most names it has only the part that somebody owns, such as `*.example.com`, and a server at home is only "(own network)". If you have a domain of your own, its name can be there. None of these lines are in the report.

## Report a fault

1. In [Settings › Troubleshoot](settings:trouble), select **Create report**, then **Copy**.
2. Press **Report it on GitHub**. You need an account there.
3. Say what you did, what you expected and what you saw instead, and paste the report under it.

Everybody can read what you write there, so leave out names, addresses and keys, also in pictures of your screen.

## Behind a proxy

Most of what Sidegrid asks for doesn't go through a proxy: see [Proxies](what-is-sent.md#proxies).

## A hole in the security

If you find a way to reach, read or change what one shouldn't, don't write it where everybody can read it. Report it privately: open the [security page of Sidegrid on GitHub](https://github.com/F3NN3X/sidegrid/security), and press **Report a vulnerability**.
