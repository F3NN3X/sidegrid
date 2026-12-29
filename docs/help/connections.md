# What you can connect

Some values need your yes first, or an address and a key. All of these are under [Data sources](studio:sources).

Connections that need attention appear first, followed by those providing data, those with no data and those awaiting setup. Filter the list or select a card for details. Enter the requested information, select **Test** to check the connection, then **Save** or **Sign in**. **Turn off** keeps the settings. Select **Add another** for a second connection. Sidegrid sends credentials only to the specified address and excludes them from backups.

[Marketplace](studio:marketplace) packages add connection types. These cannot connect to this PC through localhost. After a failed sign-in or a refused key, Sidegrid waits 30 minutes before retrying. Repeated failures extend the delay up to a day to avoid account lockouts. A key that worked before is tried again after a minute, then later each time, up to 30 minutes. If the server refuses only some readings, only those wait and the others go on. Select **Save** to try at once.

Some packages keep a live connection open, so a change shows at once. When you install one, Sidegrid shows you what it connects to and what it sends there each time. If the connection is lost, its card says **Live connection lost** and Sidegrid opens it again by itself. Until then it reads every few seconds if the package can, and otherwise the values are shown as old and then as `–`. After five minutes in which nothing uses its values, the connection rests until something does.

**Devices over SNMP.** Some packages read a NAS, switch, router or UPS over SNMP. Turn SNMP on in the device's own settings and add a user there. Then enter the device's address and choose the version the device uses:

- **SNMP v3** signs in with a user and a password, and encrypts what is read when you choose an encryption. With **None**, anyone on your network can read it. Choose the same sign-in method and encryption as on the device. Those marked "old" are for devices that have nothing better.
- **SNMP v2c** isn't encrypted. Its community works like a password that anyone on your network can read, so use one that you use nowhere else.

Sidegrid can only read a device this way and never changes anything on it. It works only for devices on your own network. If there is no answer, check the address and that SNMP is on. With v2c, a wrong community gives no answer either. If the device doesn't take the user, Sidegrid tries once more after a minute if it worked before. After that it waits half an hour, and longer each time.

Rust Panel and InfoPanel 2 stand at the top, under **Sensors of this PC**. Rust Panel needs nothing on this PC, and on another one only a code: see [Sensor source](values.md#sensor-source). Both can be used at once: see [Values of both programs at once](values.md#values-of-both-programs-at-once). Readings of more PCs come beside them: see [Other PCs beside this one](values.md#other-pcs-beside-this-one).

<!-- made: connections -->

## Calendar

Connect a calendar using a private iCal link from Google Calendar, Outlook or iCloud.

1. Open the settings of the calendar where you made it.
2. Copy its private address in iCal format. It ends in .ics most of the time.
3. Whoever has this link can read the calendar, so treat it as a password.

## Discord

See who is in your call and who talks, mute yourself, and join a channel. Discord wants each person to make a small "app" of their own for this. It's free, takes about five minutes, and you do it once. Only for Discord on this PC.

1. Open discord.com/developers/applications and sign in. The page is made for programmers. You need only two places on it.
2. Press New Application. Give it any name, such as My panel, and press Create. Make it for your own account, not for a team.
3. Open OAuth2 on the left, and turn on Public Client.
4. Under Redirects, add the address below, exactly as it is. Then save.
5. Copy the Client ID from the same page to here. Never paste the Client Secret anywhere: Sidegrid doesn't need it.
6. Start Discord on this PC, and press Sign in. Discord itself asks whether your app may do this. Press Authorize.

The address: `http://127.0.0.1:3922/sign-in/back`

## Host to ping

Measure response times for a router, server or website.

## InfoPanel 2

Connect local sensors without Rust Panel. If you have access to InfoPanel 2, start it from a terminal and paste the link it prints. Sidegrid exchanges the link for a read-only key and discards the link.

1. Quit InfoPanel: right-click its icon beside the clock.
2. Open Terminal, paste this and press Enter: & "C:\Program Files\InfoPanel\InfoPanel.exe"
3. It prints a line with “Pair the client at”. Copy the link behind that, to its very end.
4. Paste the link here and press Save.
5. Now you can close Terminal, which ends InfoPanel, and start InfoPanel as always.

## Meld Studio

Meld Studio stream status, scenes and microphone controls.

1. Start Meld Studio on this PC. It needs no password and nothing switched on.
2. Leave the address as it is.
3. To mute the microphone from here, type the name its track has in Meld Studio.

## News feed

Shows the headlines of a site in the News headlines widget. Tap one for its summary. You can add up to 12.

1. Look for RSS, Atom or Feed on the site, often at the foot of a page.
2. Copy the address of that link and paste it here. The address of the website itself doesn't work.
3. On the internet it has to start with https://. On your own network http:// works too.

## OBS Studio

OBS Studio stream status, scenes and bitrate.

1. In OBS, open Tools and then WebSocket Server Settings.
2. Turn the server on.
3. Choose Show Connect Info, and copy the password.

## OpenRGB

Profiles, colors and brightness for the lights that OpenRGB knows. Only on this PC.

1. Install OpenRGB 0.7 or newer on this PC, and see that it finds your lights.
2. In OpenRGB, open SDK Server and start the server. Have it start with OpenRGB in its settings.
3. Save a profile in OpenRGB with your lights as they are now. Loading it brings them back.
4. Leave the port as it is.

## Sensors of another PC

Show temperatures, loads and fans of another PC beside those of this one. Rust Panel has to run there. Up to four PCs.

1. On the other PC, open Rust Panel's settings, Data API, and select Let a PC in.
2. Enter a name for that PC here, and its address with the port, such as `http://192.168.1.20:39210`.
3. Enter the six letters and press Save. They are valid once, for five minutes.

## Spotify

See and control what plays in Spotify, also on your phone or a speaker. Spotify wants each person to make a small "app" of their own for this. It takes about five minutes, and you need Spotify Premium. Every six months Spotify signs you out, and then you press Sign in again.

1. Open developer.spotify.com/dashboard and sign in with your own Spotify account. Accept the terms if it asks.
2. Press Create app. Give it any name without Spotify in it, such as My panel, and any description.
3. Under Redirect URIs, add the address below, exactly as it is.
4. Tick Web API, accept the terms and press Save.
5. Copy the Client ID to here. Never paste the Client secret anywhere: Sidegrid doesn't need it.
6. Press Sign in, on this PC. Your browser opens Spotify's page, and there you press Agree.

The address: `http://127.0.0.1:3922/sign-in/back`

## Steam

Sidegrid reads your Steam profile, friends and games. Your API key permits more than this. Revoke it at steamcommunity.com/dev/apikey.

1. Open steamcommunity.com/dev/apikey, sign in there and make a key. As the domain you can type localhost.
2. Copy the key to here.
3. Steam shows friends and games only when your profile's privacy settings let everybody see them.

## Stream Deck

Creates virtual decks on this PC. Assign keys in the Stream Deck app.

1. Start the Stream Deck app, and save this.
2. Add a deck here.
3. The Stream Deck app asks whether to trust Sidegrid. Say yes when it shows the same code as here.
4. In the Stream Deck app, choose the new deck and put keys on it.

## Streamer.bot

Runs the actions you choose. Turn on Streamer.bot actions in Settings › Safety first.

1. In Streamer.bot, open Servers/Clients and then WebSocket Server. Leave Endpoint at /.
2. Turn on Authentication and Enforce there, and enter a password. Without both, every program on this PC can run your actions.
3. Press Start Server, and leave Auto Start on.

## Twitch

Live status, viewer count and chat. Sidegrid only reads, unless you turn on Twitch buttons in Settings › Safety.

## Weather location

The weather where you are: now, the next hours and the next days.

## YouTube

Sidegrid reads live status, viewer count and chat. This grants read access to your entire YouTube account. Revoke access at myaccount.google.com/connections.

1. YouTube gives each Google project 10,000 units a day, so you make one of your own. Open console.cloud.google.com and create a project.
2. Turn on YouTube Data API v3 for it.
3. Open Google Auth Platform, press Get started, and choose External under Audience.
4. Under Audience, press Publish app, so that it says In production. While it says Testing, Google signs you out every 7 days.
5. Under Clients, create a client of the type Desktop app. Copy its client ID and its client secret to here at once: Google shows the secret only then.
6. When you sign in, Google says that it hasn't verified this app. That is right for a client of your own: press Advanced, then go on to it.

<!-- end -->
