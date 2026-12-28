# What Sidegrid sends, and to whom

Sidegrid needs no account. It sends no statistics, and nothing about how you use it. What leaves your PC is listed here: what it takes to fetch something you asked for, or to show it.

Whoever is asked sees your internet address, as with any visit to a website. Most services are also told that it is Sidegrid that asks, which version, and where its code is.

## What it does by itself

| What | When | To where | What is in it | To switch it off |
| --- | --- | --- | --- | --- |
| Look for a new version of Sidegrid | Shortly after it starts, and once a day | `sidegrid.themely.dev` and `github.com`, both | A request for the list of versions. Nothing about you or your PC | **Look for updates**, in [Settings › Updates](settings:updates) |
| Fetch a new version | When you install it, or by itself with **Fetch them in the background** | The same two, and the file servers of GitHub | A request for the file | **Fetch them in the background** is off unless you switch it on |
| Ask Themely for its list of packages | While a package from Themely is installed: two minutes after it starts, then every six hours, or half an hour after it couldn't be reached | `themely.dev` | A request for the whole list. When a package has to be signed anew, which one it is | It stops when you remove the last package from Themely |
| Update packages from Themely | With that list | `themely.dev` | Which package it is, and your sign-in when the package costs something | **Update packages by themselves**, in [Settings › Updates](settings:updates) |
| Read the sensors | All the time | Rust Panel, on this PC at `127.0.0.1:39210`, or what answers in the same way at `127.0.0.1:3921`, or at the address you gave | A request for the readings. To the address you gave also the key that Rust Panel there gave Sidegrid, and once the code for it, with the name of your PC | It stays on this PC unless you give another address |
| Read the sensors of InfoPanel 2 | Once a second, when it is connected and is the one that is read | InfoPanel 2, on this PC only | A request for the readings, with the key it gave Sidegrid | Remove InfoPanel 2 under [Data sources](studio:sources) |

## Themely

[Themely](packages.md) is asked when you open the Marketplace, install from it or bring a package as a file, which it may know. It is asked by itself only as above.

- **Pictures** of packages are fetched by your PC when you look at them, from `themely.dev` and `storage.themely.dev`, and kept for a day. Themely hears which package it is.
- **Try it, Install and Update** fetch the package. Themely hears which one. A package you try is fetched without your sign-in.
- **Buy on Themely** opens its page in your browser. Sidegrid sees no card and no password.
- **Sign in** asks `themely.dev` for a code, which you type there. What Sidegrid asks for is to download what you bought, and to see your favourites and downloads. Your sign-in goes to `themely.dev` only: when Sidegrid asks what you bought, like and downloaded, when you install a package, which is then among your downloads there, and when an update needs it. An update of what is free is fetched without it.
- **Sign out**, in your account in the Marketplace, forgets the sign-in on this PC. To end it at Themely too, do that in your account there.

## Pictures, web pages and fonts

| What | When | To where | What is in it | To switch it off |
| --- | --- | --- | --- | --- |
| A picture from the internet on a screen | While a screen shows it, asked again after an hour | The server in the address, by `https` | The address. It is told the name Sidegrid, not the version | Choose a picture from your library, or take it off |
| The **Web page** widget | While it can be seen, and again as often as you set | The site you gave. Each display loads it itself, so the site sees that device | The address, with what you put into it from the widget's settings. A YouTube video comes from `www.youtube-nocookie.com`, which also hears the address of the display's page, such as `http://127.0.0.1:3922` | Take the widget off |
| A font from Google | Once, when you press **Get it from Google** | `fonts.googleapis.com` and `fonts.gstatic.com` | The name of the font and its weights | Use another font |

A screen or a widget that somebody else made can name such a picture or page. Its server then sees your internet address. A web page can fetch whatever it likes, from whoever it likes.

## What you connect

Nothing here is asked before you add the connection under [Data sources](studio:sources). To end one, press **Turn off** or remove it.

| Connection | When | To where | What is in it |
| --- | --- | --- | --- |
| Weather place | While connected, about as often as the service has something new | `api.met.no`, or `api.open-meteo.com` | Where your place is, as latitude and longitude |
| Weather place, searching for it | When you search | `geocoding-api.open-meteo.com`, whichever service you chose | The name you type, and the language |
| Calendar | While connected, every 15 minutes | The private link you gave | The link |
| Steam | While connected: what you play, every half minute, so that your play time is counted, and every 3 seconds while something uses it. The rest only while something uses it | `api.steampowered.com`, and Steam's servers for pictures | Your key, and whose profile it is |
| Twitch | While something uses it: every half minute, and the chat as it comes | `id.twitch.tv`, `api.twitch.tv`, `irc-ws.chat.twitch.tv` | Your sign-in, the channel, and for the chat your name |
| YouTube | While something uses it: every half minute or minute, and the chat every 10 or 20 seconds | `accounts.google.com`, `oauth2.googleapis.com`, `www.googleapis.com` | Your own client and your sign-in |
| Host to ping | While something uses it, every 5 seconds or as you set | The hosts you named | Nothing: a connection is opened and closed |
| OBS | While connected | This PC, or the address you gave | The password, in the way OBS asks for it, and what your keys do |
| Meld Studio | While connected | This PC, or the address you gave | What your keys do. It asks for no password |
| Stream Deck | While connected | The Stream Deck app on this PC | The decks and what their keys show |

**Wave Link** needs no connection: while it runs on this PC, Sidegrid talks to it, and tells it what you change with your keys and faders. None of that leaves the PC.

"Something uses it" means that a display, the studio, a remote, a rule or an alert needs one of its values.

Signing in to Steam, Twitch or YouTube opens their own page in your browser. Removing a Twitch or YouTube connection also asks the service to end the sign-in.

**A package with a data source** talks to the servers that the question before installing names, and to the address you type, with the key you enter for it. To end that, turn off or remove its connection, or remove the package. The script of a widget or a theme has no network at all.

**Claude's limits** are asked for only after you press **Read the login and ask for Claude's limits**. Sidegrid then reads the login that Claude Code keeps, and sends it to `api.anthropic.com`, at most every five minutes. **Stop asking for Claude's limits** ends it.

**Codex' limits** are asked for only after you press **Start Codex and ask for its limits**. Codex itself then asks OpenAI for them with its own login, at most every five minutes, and tells OpenAI that Sidegrid is the program that asks. Sidegrid sends nothing. **Stop asking for Codex' limits** ends it.

The other things about [coding agents](coding-agents.md) stay on this PC.

Music, volumes and notifications are read from Windows, and aren't sent to any service.

## Your own network

Sidegrid listens so that displays can show your screens. It listens to this PC only, until you switch on **Let other devices connect** in [Settings › Network](settings:network). The port is 3922 unless you change it.

With it on, devices with a private address get an answer, as those in your own network have, and so do those in a VPN such as Tailscale that this PC is in. The internet gets none. What goes between them isn't encrypted. A device that you haven't let in gets nothing of yours but the version and the name of your PC. What one gets after you let it in with its code:

- A **display** gets what its screen shows, private things on it too. It also gets the [alerts](alerts.md#who-sees-it) that come on it, with all they say. An alert about the load of the processor or about memory names the one program that uses the most, unless it is on the island. The list of your programs goes only to a display whose screen shows it.
- A **remote** is told names of displays, pages, screens and alerts, and reads values only when you let it: see [Remotes](remotes.md).
- A **PC that may edit** gets your screens, widgets, themes and library: see [Edit from another PC](displays.md#edit-from-another-pc).

Switch **Let other devices connect** off, or press **Send away** beside one.

## Proxies

Sidegrid's own requests don't go through a proxy, except looking for updates, and reading a sensor program at another address than `127.0.0.1` or `localhost`, when the environment names one.

## What opens in your browser

Links that you press, such as to Themely, GitHub or a service's own page, open in your browser. They are then between you and that site.

The windows of Sidegrid are drawn by Microsoft's WebView2, which follows the settings of Windows. The installer fetches it from Microsoft when your PC doesn't have it.

## A fault report

Sidegrid sends none, and nothing when it stops by itself. You can [make a report](troubleshooting.md#report-a-fault) and give it to somebody yourself.

## What stays on this PC

Everything of yours is in `%LOCALAPPDATA%\dev.themely.sidegrid\v2`.

| What | Sealed |
| --- | --- |
| Passwords, keys, private links, and your sign-ins to Themely and other services | Yes, by Windows, for your account on this PC |
| The keys of displays, remotes and other PCs | Only a fingerprint of each is kept |
| Screens, widgets, themes, library, settings, rules, and the addresses and names of your connections | No |
| The history of values, for graphs, and what you played on Steam in the last two weeks | No |
| The history of alerts, with what each said, also a notification's message | No |
| The logs, which can have names and addresses of yours | No |
| Copies of the settings of coding agents, which can have keys in them | No. Only your Windows account can open them |
| Backups, without passwords and keys | No |
| Pictures and lists fetched from the internet | No |

With **Start with Windows** on, Windows keeps a line that starts Sidegrid. With the **sidegrid command** on, a folder of its own is on your PATH.
