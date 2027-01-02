# What Sidegrid sends, and to whom

Sidegrid needs no account. It sends no statistics, and nothing about how you use it. What leaves your PC is listed here: what it takes to fetch something you asked for, or to show it.

Each service sees your IP address. Most also receive the Sidegrid name, version and source code address.

## What it does by itself

| What | When | To where | What is in it | To switch it off |
| --- | --- | --- | --- | --- |
| Check for a new version of Sidegrid | Shortly after startup, and daily | `sidegrid.themely.dev` and `github.com`, both | A request for the version list. Nothing about you or your PC | **Check for updates**, in [Settings › Updates](settings:updates) |
| Download a new version | When you install it, or automatically with **Download updates in the background** | The same two, and GitHub's file servers | A request for the file | **Download updates in the background** is off unless you turn it on |
| Ask Themely for its list of packages | While a package from Themely is installed: two minutes after it starts, then every six hours, or half an hour after it couldn't be reached | `themely.dev` | A request for the whole list. When a package has to be signed anew, which one it is | It stops when you remove the last package from Themely |
| Update packages from Themely | With that list | `themely.dev` | Which package it is, and your sign-in when the package costs something | **Update packages automatically**, in [Settings › Updates](settings:updates) |
| **Connection health**: see where the connection has trouble | Every two seconds while something uses its values, and otherwise not at all | Your router, `1.1.1.1` and `1.0.0.1` of Cloudflare, and the first five or so devices on the way there, which finds your provider | An echo, also called a ping, with the word `sidegrid`. Where echoes are blocked, a connection to Cloudflare is opened and closed | Remove the widget, and whatever else uses its values |
| Read the sensors | All the time | Rust Panel, on this PC at `127.0.0.1:39210`, or what answers in the same way at `127.0.0.1:3921`, or at the address you gave | A request for the readings. To the address you gave also the key that Rust Panel there gave Sidegrid, and once the code for it, with the name of your PC | It stays on this PC unless you give another address |
| Read the sensors of another PC beside this one | Once when Sidegrid starts or you save it, and every two seconds while something uses its values and for 30 seconds after that. While it doesn't answer: every ten seconds when something uses its values, and otherwise once a minute | Rust Panel at the address you gave | A request for the readings, with the key that Rust Panel there gave Sidegrid, and once the code for it, with the name of your PC | Remove that PC under [Data sources](studio:sources), or turn it off there |
| Read the sensors of InfoPanel 2 | Once a second, when it is connected and is the one that is read | InfoPanel 2, on this PC only | A request for the readings, with the key it gave Sidegrid | Remove InfoPanel 2 under [Data sources](studio:sources) |

## Themely

[Themely](packages.md) is asked when you open the Marketplace, install from it or bring a package as a file, which it may know. It is asked by itself only as above.

- **Pictures** of packages are downloaded by your PC when you view them, from `themely.dev` and `storage.themely.dev`, and kept for 30 days. Themely learns which package it is.
- **Preview, Install and Update** download the package. Themely learns which one. A preview download doesn't use your sign-in.
- **Buy on Themely** opens its page in your browser. Sidegrid sees no card and no password.
- **Sign in** requests a code from `themely.dev`. Enter it there to allow downloads and access to purchases, favourites and download history. Sidegrid sends credentials only to Themely for these checks, installations and updates that require them. Installs appear in download history. Free updates need no sign-in.
- **Send to Themely** sends a widget, a theme, a screen or a data source of yours, only when you select **Send** or **Send and publish** in its last step. Before that, Themely hears the name and the version you typed. The file has what the dialog lists under **In the file**, with your publisher name as its author. For a data source that is its whole folder, as it is. The sign-in for it is another one: Sidegrid keeps it in memory until it closes, for a day at most, and sends it only to `themely.dev`. While it is known, Themely is asked how what you sent stands and isn't settled yet, each time you open **Yours**. For ten minutes after sending it is asked only about that package. See [Publish on Themely](own-packages.md#publish-on-themely).
- **Sign out**, in your Marketplace account, removes the sign-in from this PC. To revoke it on Themely too, use your account there.

## Pictures, web pages and fonts

| What | When | To where | What is in it | To switch it off |
| --- | --- | --- | --- | --- |
| A picture from the internet on a screen | While a screen shows it, asked again after an hour | The server in the address, by `https` | The address. It is told the name Sidegrid, not the version | Choose a picture from your library, or take it off |
| The **Web page** widget | While it can be seen, and again as often as you set | The site you gave. Each display loads it itself, so the site sees that device | The address, with what you put into it from the widget's settings. A YouTube video comes from `www.youtube-nocookie.com`, which also hears the address of the display's page, such as `http://127.0.0.1:3922` | Take the widget off |
| **Edit**, for a **Web page** card without its own browser | Once for each address, while you look at the card in Edit | The site, from this PC | The address, without cookies or a sign-in, to see whether the site can be shown in a card. Only sites on the internet are asked | Remove the address |
| The **Web page** widget with **Show in Sidegrid's own browser** | While it can be seen, for up to 5 minutes after, and while you sign in. With **Keep running**, for as long as the display shows that screen, and for up to 5 minutes after | The site you allowed, from this PC | The address and your sign-in, as in a browser, and the device under **Site sees** | Turn it off on the card, or remove the site under Settings › Safety |
| A font from Google | Once, when you select **Download from Google** | `fonts.googleapis.com` and `fonts.gstatic.com` | The font name and weights | Use another font |

A screen or a widget that somebody else made can name such a picture or page. Its server then sees your internet address. A web page can fetch whatever it likes, from whoever it likes.

## What you connect

Nothing here is asked before you add the connection under [Data sources](studio:sources). To end one, press **Turn off** or remove it.

| Connection | When | To where | What is in it |
| --- | --- | --- | --- |
| Weather place | While connected, about as often as the service has something new | `api.met.no`, or `api.open-meteo.com` | Where your place is, as latitude and longitude |
| Weather place, searching for it | When you search | `geocoding-api.open-meteo.com`, whichever service you chose | The name you type, and the language |
| Calendar | While connected, every 15 minutes | The private link you gave | The link |
| Steam | While connected: what you play, every half minute, so that your play time is counted, and every 3 seconds while something uses it. The rest only while something uses it | `api.steampowered.com`, and Steam's servers for pictures, also those of your friends while **Friends** shows pictures | Your key, and whose profile it is |
| Twitch | While something uses it: every half minute, and the chat as it comes | `id.twitch.tv`, `api.twitch.tv`, `irc-ws.chat.twitch.tv` | Your sign-in, the channel, and for the chat your name |
| Twitch buttons, when they are on | When a button is pressed | `id.twitch.tv`, `api.twitch.tv` | Your sign-in, and what the button is for: the title and category, the length of an ad, or the channel for a shout-out |
| YouTube | While something uses it: every half minute or minute, and the chat every 10 seconds, or the interval you choose. Once half of your daily units are used, half as often: at most every 20 seconds, never slower than every 2 minutes | `accounts.google.com`, `oauth2.googleapis.com`, `www.googleapis.com` | Your own client and your sign-in |
| Spotify | Once when Sidegrid starts and when you sign in. Then every 10 seconds while a display shows it, every 30 while it's paused or nothing plays, at the end of a song, and when you touch a button or open a playlist | `accounts.spotify.com` for the sign-in, `api.spotify.com`, and `scdn.co` or `spotifycdn.com` for the cover | The Client ID of your app, your sign-in, what you touched, and the words you search for. Spotify answers with what plays, what comes next, the names of your devices, and your playlists and Liked Songs when you open them. They are kept only in memory, and only the Studio and the displays that show them are told |
| News feed | When you save it or press **Test**, and every 15 minutes while something uses its headlines. After a failure sooner: after half a minute, then after twice as long each time, up to an hour. While this PC has no internet, it is tried again within a minute each time | The address you gave | The address, and which version of the feed Sidegrid has already. Pictures and links in a feed are never opened |
| Discord | When Sidegrid starts, while something uses it and for five minutes after, and as long as Sidegrid runs once it has muted you. The website when you sign in or remove it, and about once a week for a new sign-in | Discord on this PC, and `discord.com` for the sign-in | On this PC: the Client ID of your app, your sign-in, mute, deafen, leave and join, and which channels you chose. While you choose them, it is asked for all your servers and their channels. To the website: the Client ID and your sign-in. Discord answers with your call and the names in it. They are kept only in memory, and only the Studio and the displays that show them are told |
| Host to ping | While something uses it, every 5 seconds or as you set | The hosts you named | Nothing: a connection is opened and closed |
| OBS | While connected | This PC, or the address you gave | The password, in the way OBS asks for it, and what your keys do |
| Streamer.bot | While connected: its list of actions every 20 seconds while something shows it, and otherwise once a minute. Right after connecting, once without the password, to see whether it lets anybody in | This PC, or the address you gave | An answer that is worked out from the password, never the password itself, and the action a button runs |
| Meld Studio | While connected | This PC, or the address you gave | What your keys do. It asks for no password |
| OpenRGB | While connected | OpenRGB on this PC | The name Sidegrid, and what your buttons do to the lights. Also to turn them off for sleep and on again, if you chose that. Its answers have the names and serial numbers of your lights, and Sidegrid passes on only the names |
| Stream Deck | While connected | The Stream Deck app on this PC | The decks and what their keys show |

**Wave Link** needs no connection: while it runs on this PC, Sidegrid talks to it, and tells it what you change with your keys and faders. None of that leaves the PC.

"Something uses it" means that a display, the studio, a remote, a rule or an alert needs one of its values.

Signing in to Steam, Twitch, YouTube or Spotify opens their own page in your browser. Removing a Twitch or YouTube connection also asks the service to end the sign-in.

**Data source packages** contact the servers listed before installation and the address you enter, using the key you provide. Disable or remove the connection or uninstall the package to stop requests. Widget and theme scripts have no network access.

Codex limits are requested only after you select **Start Codex to check limits**. Sidegrid itself sends nothing. Codex uses its own sign-in to contact OpenAI at most once every five minutes. Codex identifies Sidegrid as the requesting app. Select **Stop checking Codex limits** to stop.

The other things about [coding agents](coding-agents.md) stay on this PC.

Music, volumes and notifications are read from Windows, and aren't sent to any service.

**Devices over SNMP**, such as a NAS, are asked by a package for the values named before installation, as often as it says. Sidegrid sends this only to addresses on your own network. With SNMP v3 your password isn't sent. With v2c the community is sent unencrypted with every question.

## Your own network

Sidegrid listens so that displays can show your screens. It listens to this PC only, until you switch on **Let other devices connect** in [Settings › Network](settings:network). The port is 3922 unless you change it.

Network access accepts devices with private addresses, including supported VPNs such as Tailscale, and rejects public addresses. Use it only on a network you trust: what goes over it is encrypted only on devices that use [a secure connection](displays.md#a-secure-connection). Unpaired devices can see your PC name, the Sidegrid version and the addresses under **Local web addresses** in [Settings › Network](settings:network). Pairing grants the following access.

- A **display** receives its screen contents and [alerts](alerts.md#who-sees-it), including private text. CPU and memory alerts outside the island include the name of the busiest app. The full app list goes only to displays that show it.
- A **remote** is told names of displays, pages, screens and alerts, and reads values only when you let it: see [Remotes](remotes.md).
- A **PC with editing access** gets your screens, widgets, themes and library: see [Edit from another PC](displays.md#edit-from-another-pc).

Turn off **Let other devices connect**, or unpair a device or remote, or revoke a PC's access.

## Proxies

Sidegrid's own requests don't go through a proxy, except looking for updates, and reading a sensor program at another address than `127.0.0.1` or `localhost`, when the environment names one.

## What opens in your browser

Links that you press, such as to Themely, GitHub or a service's own page, open in your browser. They are then between you and that site.

The windows of Sidegrid are drawn by Microsoft's WebView2, which follows the settings of Windows. The installer fetches it from Microsoft when your PC doesn't have it.

## A fault report

Sidegrid sends none, and nothing when it stops by itself. You can [make a report](troubleshooting.md#report-a-fault) and give it to somebody yourself.

## What stays on this PC

Your data folder is `%LOCALAPPDATA%\dev.themely.sidegrid\v2`.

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

With **Start with Windows** on, Windows keeps an entry that starts Sidegrid. With **Enable the sidegrid command** on, a folder of its own is on your PATH.
