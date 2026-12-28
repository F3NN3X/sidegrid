# What stays on every page

Some things should stay while the pages change: a rail with a button for each page, what is playing, a clock. Pin them once and they are on every page of the screen.

## Pin something

1. In [Edit](studio:edit), select **Pinned** beside the pages, or the pinned items. The page shows faded behind them.
2. Select **Add**, and choose **Page rail**, **Second rail**, **Now playing**, **Agents** or **Status bar**, or any widget.
3. Drag it to an edge, or choose the edge on the right under **Pinned to**.

To pin a widget already on a page, right-click it and choose **Pin to every page…**. The same menu on a pinned item returns it to the page.

On the right you choose the rest:

- **Make room** takes its place off the page. **Float on top** lies over it.
- **Swipe to reveal** is there when it floats at an edge. Swiping in from that edge shows it.
- **Shown on** says whether it is on all pages or only on some.

To hide all of this on one page, go to **Page**, select the empty area beside the widgets, and turn off **What is pinned**.

## The page rail

Most templates include a page rail. In [Edit](studio:edit), select a button to edit it or select the space beside the buttons to edit the rail. The list follows their order from the top or left. Use the arrows to reorder items, the cross to remove one and the back arrow to return.

- **Pages** adds a button for each page automatically. Each [group](#groups-of-pages) shares one button. Hide a button with the eye icon. Reordering pages also changes their order above the canvas. Edit a page for its name, icon and badge. Select **Pages** for shared styling. Swipes and page commands can still reach hidden pages.
- **Add to the rail** has the rest: your own button, a small widget, a spacer and preset buttons.
- **Spacer** pushes following items to the end.

Each button has a name, icon, tap action and hold action. **Show badge when** sets the condition for a dot. Half-width buttons appear in pairs. A single button is centred. Below about 100 px, buttons stack to keep them easy to tap.

## Groups of pages

A group is a page with others under it, such as Homelab with Servers and Storage. It has one button on the page rail, and its own buttons switch between its pages.

In the page row in [Edit](studio:edit), drag a page onto another one. They become a group, and its buttons appear on the edge opposite your rail.

A note under the row says where the buttons are. Choose another edge there, or **No buttons**. `Ctrl+Z` undoes the group and its buttons in one step.

### Put more pages in it

- Drag a page anywhere into the group. Dragged out, the page stands alone again.
- To add several, right-click a page, choose **Add to group…**, and check them.
- **New page in this group**, in the same menu, adds an empty one.
- Without a mouse, `Ctrl+K` finds the same.

While you drag, a line shows that the page goes between two others, and a frame that it joins a group. A label at the pointer says the same.

### Change the group

Select its first page, then the empty area beside the widgets. Under **Pages of the group** you move or remove pages, add more and choose where the buttons are. The eye icon hides a page's group button. **Edit buttons** opens their rail.

- The first page names the group and has its button on the page rail. That button stays marked while any page of the group is shown.
- A page in a group has its button there, also if it was hidden before. Removed from the group, it has a button on the page rail again.
- Grouped pages follow the first one, so a swipe, **Next page** and **Previous page** reach them from there. They move with the first page.
- There is one step only. When you put the first page of a group into another group, all of its pages come along.
- When the first page is removed, the others stay, and stand by themselves again.

All page groups share one set of buttons. If the opposite edge is occupied, Sidegrid chooses a free edge. **No buttons** hides group buttons until you select an edge again. Other rail items remain. Move the rail under **Pinned**.

## A second rail

Group buttons are on a rail like any other, and you can add one yourself, such as with custom buttons.

1. Select **Pinned**, then **Add**, then **Second rail**. It is available once the screen has a rail, and goes to the opposite edge.
2. Choose the **Second rail contents**.

- **Pages of the group** has a button for each page of the current group. On a page in no group, a rail with nothing else on it is hidden.
- **Custom buttons** starts with three buttons, which you can change.
- **Empty** starts with one button.

Edit it like the page rail: select it, or one of its buttons.

## How a rail looks

Choose a rail and open **Appearance**. The four presets at the top fill in the settings below. **Theme default** resets them all, except the names.

- **Icons** and **Names** set their size. With small icons the buttons are shorter too.
- **Current page** sets how its button is marked: filled, outlined, a side indicator or colour only.
- **Button spacing** and **Button alignment** apply when there is extra room. A spacer on the rail takes that room first.
- **Rail corners** and **Button corners** set how round they are. Where the theme controls the corners, they stay as they are.

The colours are always the theme's.

## A rail with the pages, a button and a clock

1. Select **Add to the rail**, and choose **Mute the microphone**. With several microphones, each has its own entry: **Mute** and its name.
2. Add a **Spacer**, and then **Clock**. The clock is at the far end.
3. Select a page in the list. Under **A mark while**, select **Choose a value** and choose **Agents waiting for an answer**. The page shows a dot while a coding agent waits for you.

> [!NOTE]
> **Screens** opens a list of your screens of this size. It contains those that exist when you add it: for a new one, edit the button and add it under **When tapped**.

## The same on other screens

Select the empty area beside the pinned items, then **Use on every screen of this size…**. Choose the screens. Their pinned items are replaced.

What only comes when something happens is better on [the island](island.md).
