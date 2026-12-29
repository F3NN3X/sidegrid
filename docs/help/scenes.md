# Scenes

A scene is several actions with one name, such as **Start streaming**: unmute the microphone, show a scene in OBS, start the stream and open a page. You find them under [Rules › Scenes](studio:rules/scenes).

## Make one

1. Select **New scene**, and give it a name. An icon is optional.
2. Select **Choose action**, and then **Next action** for each further step.
3. Open a step to change it. **Wait first** waits so many seconds before it, up to 60.
4. Select **Try it**. It does everything now, for real.

Mute, record and the like have **Set to**. Choose **On** or **Off** in a scene, so that it always ends the same way, whatever was on before.

Changes save automatically. Press `Ctrl+Z` to undo.

## When a step fails

**Stop the scene** leaves out the steps after it. The steps before it stay done: nothing is taken back. **Go on** does the rest anyway. The scene then says which step failed, and why.

## Run it from a display

- The widget **Scenes** has a button for each scene you choose. It shows which step is running, and why a scene stopped.
- Any other button can do it too: choose **Run action**, then **Run a scene**. See [Make a button](programs.md#make-a-button).

Sidegrid on your PC does the steps, so a scene also finishes when the display changes its page or loses its connection. A scene that is already running isn't started a second time. If Sidegrid quits, the scene ends there.

**Go to a page** and **Show another screen** are for the display where the button was pressed. A page that this display's screen doesn't have makes the step fail.

## What a scene may do

A scene brings no permission of its own:

- A program or a game starts only if that's allowed in [Settings › Safety](settings:safety).
- Stream Deck keys are pressed only from a display with **Press Stream Deck keys** on.
- If one step has to be held or tapped twice, such as starting a stream, the button for the whole scene has to be.
- A display can only run the scenes that its own screen has a button for.

Screens and widgets from somebody else can't run your scenes. A screen you share with others doesn't include them either.
