# What you can connect

Some values need your yes first, or an address and a key. All of these are under [Data sources › Connections](studio:sources/connections).

Press **Add** beside one, fill in what it asks, and press **Save**, or **Sign in** where that stands there. **Try** says first whether it answers. **Turn off** stops one for a while, and what you filled in stays. What it brings is then under [All values](studio:sources/values), and the widgets that show it begin to work. A password or a key goes only to the address you enter it for. It is never shown again, and is in no backup.

A package from the [Marketplace](studio:marketplace) can bring more kinds. They stand in the same list once it is installed. They never go to this PC itself, such as `localhost`. When a server doesn't take the name and the password you gave one of these, Sidegrid tries the same ones again only after half an hour, and then later each time, up to a day, so that the server doesn't lock you out. Corrected ones are tried at once.

<!-- made: connections -->

## Calendar

Any calendar that gives a private link, such as Google's, Outlook's or iCloud's.

1. Open the settings of the calendar where you made it.
2. Copy its private address in iCal format. It ends in .ics most of the time.
3. Whoever has this link can read the calendar, so treat it as a password.

Under your calendars you set from how many minutes before it an appointment is near. It is the same for all of them, and 15 until you change it.

## Host to ping

How long hosts of your choice take to answer, such as your router, a server or a website.

## Meld Studio

Meld Studio: whether you are on air, with the scenes and the microphone.

1. Start Meld Studio on this PC. It needs no password and nothing switched on.
2. Leave the address as it is.
3. To mute the microphone from here, type the name its track has in Meld Studio.

## OBS Studio

OBS Studio: whether you are on air, with the scenes and the speed of the stream.

1. In OBS, open Tools and then WebSocket Server Settings.
2. Turn the server on.
3. Choose Show Connect Info, and copy the password.

## Steam

Your profile, your friends, your games and what you play now. A Steam key can't be limited to that. You can take it back at steamcommunity.com/dev/apikey.

1. Open steamcommunity.com/dev/apikey, sign in there and make a key. As the domain you can type localhost.
2. Copy the key to here.
3. Steam shows friends and games only when your profile's privacy settings let everybody see them.

## Stream Deck

Adds decks of its own to the Stream Deck app on this PC. You put the keys on them there.

1. Start the Stream Deck app, and save this.
2. Add a deck here.
3. The Stream Deck app asks whether to trust Sidegrid. Say yes when it shows the same code as here.
4. In the Stream Deck app, choose the new deck and put keys on it.

## Twitch

Whether you are live, how many watch, and your chat. Sidegrid only reads.

## Weather place

The weather where you are: now, the next hours and the next days.

## YouTube

Whether you are live, how many watch, and your chat. Sidegrid only reads, but what you allow is reading your whole YouTube account. You can take it back at myaccount.google.com/connections.

1. YouTube gives each Google project 10,000 units a day, so you make one of your own. Open console.cloud.google.com and create a project.
2. Turn on YouTube Data API v3 for it.
3. Open Google Auth Platform, press Get started, and choose External under Audience.
4. Under Audience, press Publish app, so that it says In production. While it says Testing, Google signs you out every 7 days.
5. Under Clients, create a client of the type Desktop app. Copy its client ID and its client secret to here at once: Google shows the secret only then.
6. When you sign in, Google says that it hasn't verified this app. That is right for a client of your own: press Advanced, then go on to it.

<!-- end -->
