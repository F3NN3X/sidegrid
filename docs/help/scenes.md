# Scenes

A scene is several actions with one name, such as **Start streaming**: unmute the microphone, show a scene in OBS, start the stream and open a page. You find them under [Rules › Scenes](studio:rules/scenes).

## Make one

1. Select **New scene**, and give it a name. An icon is optional.
2. Select **Choose action**, and then **Next action** for each further step.
3. Open a step to change it. **Wait first** waits so many seconds before it, up to 60.
4. Select **Try it**. It lists the steps and asks first, because it does everything for real. If the scene changes before it starts, you see the new steps and are asked again. **Stop** ends a scene that is running.

Mute, record and the like have **Set to**. Choose **On** or **Off** in a scene, so that it always ends the same way, whatever was on before.

Changes save automatically. Press `Ctrl+Z` to undo.

## When a step fails

**Stop the scene** leaves out the steps after it. The steps before it stay done, until you [go back](#go-back). **Go on** does the rest anyway. The scene then says how many steps failed, and which, until you run it again.

## Go back

After a scene has run, **Back** puts things as they were before it. You find it next to the scene in the widget **Scenes** and beside **Try it**. Any other button can do it too: choose **Run action**, then **Go back from a scene**.

Each step says whether it can go back.

- **Can go back**: volume, mute, output and microphone of Windows, volume, gain and mute in Wave Link, your microphone in OBS, Meld Studio and Discord, the page and the screen of the display that ran the scene, and lights in OpenRGB.
- **Can't go back**: programs and games it started, OBS and Meld Studio scenes, recordings and streams, music, Twitch, Streamer.bot and Stream Deck keys. The same goes for everything from packages, such as lamps in Home Assistant: a package can't tell Sidegrid how things were.

Only what is still as the scene left it goes back. If you turned the volume up since, it stays there, and the scene says so. If you run a scene twice, Back still goes to how it was before the first time.

- **Two scenes change the same thing**: it belongs to the scene you ran last. Going back from the first leaves it alone. Going back from the last brings what there was before both.
- **Something can't go back now**, for example because OBS isn't running: the scene says so and keeps it. Press **Back** again later.
- **Windows uses another microphone for calls**: the scene's one is for calls too, and Back can't bring two. The microphone then stays as the scene chose it.
- **After Sidegrid was restarted**: lights no longer go back, and a muted microphone stays muted.
- **On a display**: Back turns only that display's own page. If the scene ran on another display and only turned its page, Back says there is nothing to go back to here. In Studio it turns the pages of all displays.

A narrow **Scenes** card, below 200 pixels, has no room for the Back button.

## Let it run by itself

A scene can run without a button: the sound goes down while you stream, or the lights turn blue while a game runs. Open the scene, and choose a value under **Run by itself when**, such as *Streaming in OBS*.

- **After so many seconds**: how long it has to be true before the scene runs. It has to be over for as long before the scene goes back. That is 3 seconds until you change it.
- **Go back when it is over** puts back what the scene changed, as **Back** does. Turn it off to keep it.

You have the last word. If you press **Stop** or **Back**, the scene leaves everything alone until its condition was over once. What you ran yourself doesn't go back by itself either.

Nobody may be there when it runs, so such a scene can change only sound and lights. Programs, streams, pages and everything from packages still need a press. It can mute a microphone, but never turn one on or up, nor choose another one, so those aren't offered: after it muted yours, press **Back** to turn it on again. In Wave Link any channel can be a microphone, so a channel that is at 0 stays there too.

- After you change its steps or its condition, the scene waits until the condition becomes true the next time.
- It runs once in 30 seconds at most.
- If Sidegrid restarts while the condition is true, the scene isn't run again, but it still goes back afterwards. Lights are the exception, as with **Back**.
- When a value is no longer known, for example because you closed OBS, the scene waits a minute before *Streaming is on* counts as over. The opposite, *Streaming is off*, is also true while OBS is closed.
- What can't go back yet, for example because Wave Link is closed, is tried again for ten minutes. After that, press **Back**.
- If you ran another scene before, this one goes back to what that scene left. Your scene can still go back after it. If you press **Back** on yours while the other one runs, what they both changed stays until the other one goes back, and then it is as it was before both.
- Don't choose a value that the scene changes itself, such as the volume it sets. It would turn itself on and off.

## Run it from a display

- The widget **Scenes** has a button for each scene you choose. It shows which step is running, and what failed. Press a scene that is running, and then **Stop**, to end it. The step it is at is finished first.
- Any other button can do it too: choose **Run action**, then **Run a scene** or **Stop a scene**. See [Make a button](programs.md#make-a-button).
- So can several fingers: see [Multi-finger gestures](displays.md#several-fingers).

Sidegrid on your PC does the steps, so a scene also finishes when the display changes its page or loses its connection. A scene that is already running isn't started a second time, also not from another display. If it fails after a while, the display where it was started says so. The scene ends early if you delete it, if you unpair the display that started it, or if Sidegrid quits.

**Go to a page** and **Show another screen** are for the display where the button was pressed. A page that this display's screen doesn't have makes the step fail.

## What a scene may do

A scene brings no permission of its own:

- A program or a game starts only if that's allowed in [Settings › Safety](settings:safety).
- Stream Deck keys are pressed only from a display with **Press Stream Deck keys** on.
- If one step has to be held or tapped twice, such as starting a stream, the button for the whole scene has to be.
- A display can only run, stop and go back from the scenes that its screen or its gestures name. It isn't told about scenes it doesn't show.
- A value can't choose the program or the game that a step starts.

Screens and widgets from somebody else can't run your scenes. If you copy such a screen, its Scenes widget starts empty: choose your own. A screen you share with others doesn't include your scenes either.
