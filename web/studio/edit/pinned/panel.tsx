import { useLayoutEffect, useState } from "react";
import { isBare } from "../../../engine/grid/together.ts";
import type { Card, Pinned } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { put } from "../../files/fields.ts";
import { FormProvider } from "../../form/around.tsx";
import { Draft } from "../../form/draft.tsx";
import { Line } from "../../form/line.tsx";
import { say } from "../../frame/messages.tsx";
import { onPage } from "../card/changes.ts";
import { wrongWith } from "../card/panel.tsx";
import { type Editing, titleOf } from "../editing.ts";
import { State } from "../several/state.tsx";
import { onItem, setLayerOn } from "./changes.ts";
import { floats, layerCards, otherRailsOf, railOf, railTitle } from "./items.ts";
import styles from "./pinned.module.css";
import { partOf } from "./rail/changes.ts";
import { RailItems } from "./rail/items.tsx";
import { RailPart } from "./rail/part.tsx";
import { RailLook } from "./rail/style.tsx";
import { othersOf, Share } from "./share.tsx";
import { Where } from "./where.tsx";

/** As long as the studio's own name for something can be. */
const LONGEST = 40;

/** Whether the page that is shown has what stays on every page. */
export function OnPage({ edit, title }: { edit: Editing; title: string }) {
  const { file, screen, page, isLayer, toLayer, toPart } = edit;
  const { island, pinned = [] } = screen;
  const rail = railOf(screen);
  const setLayer = (isThere: boolean) => {
    file.change(setLayerOn(page.id, isThere));
    const isOver = (item: Pinned) => floats(item) && pinned.some((one) => one.id === item.id && !floats(one));
    const over = file.state().doc?.pinned?.filter(isOver) ?? [];
    if (over.length === 0) return;
    const names = over.map((item) => titleOf(item as unknown as Card, edit)).join(", ");
    say(`${page.title} has widgets there, so this lies over the pages now: ${names}. Ctrl+Z takes it back.`);
  };
  return (
    <Group title={title}>
      {pinned.length > 0 && (
        <Line label="What is pinned">
          <Switch checked={page.pinned !== false} onChange={({ target }) => setLayer(target.checked)} />
        </Line>
      )}
      {island && !island.off && (
        <Line label="The island">
          <Switch
            checked={page.island !== false}
            onChange={({ target }) =>
              file.change(onPage(page.id, (now) => put(now, "island", target.checked ? undefined : false)))
            }
          />
        </Line>
      )}
      {!isLayer && (
        <Buttons>
          {rail && !rail.off && <Button onClick={() => toPart(rail.id)}>Change the page rail</Button>}
          {otherRailsOf(screen).map(
            (one) =>
              !one.off && (
                <Button key={one.id} onClick={() => toPart(one.id)}>
                  {`Change ${one.name || `the ${railTitle(one, screen).toLowerCase()}`}`}
                </Button>
              ),
          )}
          <Button icon="pin" onClick={() => toLayer(true)}>
            {pinned.length > 0 ? "Change what is pinned" : "Pin something to every page"}
          </Button>
        </Buttons>
      )}
    </Group>
  );
}

/** With nothing chosen it is about all that is pinned. */
export function LayerPanel({ edit }: { edit: Editing }) {
  const { screen, page, choose } = edit;
  const [isShared, share] = useState(false);
  const items = layerCards(screen);
  const others = othersOf(edit);
  return (
    <Details
      title="Pinned"
      help="pinned"
      about={items.length === 0 ? "Nothing yet" : items.length === 1 ? "1 thing" : `${items.length} things`}
    >
      <Group>
        <p className={styles.about}>What is pinned stays on the display while the pages change.</p>
        {items.length > 0 && (
          <div className={styles.items}>
            {items.map((item) => (
              <Button key={item.id} onClick={() => choose(item.id)}>
                {titleOf(item, edit)}
              </Button>
            ))}
          </div>
        )}
      </Group>
      {(items.length > 0 || screen.island) && <OnPage edit={edit} title={`On ${page.title}`} />}
      <Group title="Other screens">
        <Buttons>
          <Button icon="copy" disabled={others.length === 0 || items.length === 0} onClick={() => share(true)}>
            Use on every screen of this size…
          </Button>
        </Buttons>
        {others.length === 0 && (
          <small className={styles.about}>
            {`You have no other screen of ${screen.size.width} × ${screen.size.height}.`}
          </small>
        )}
      </Group>
      {isShared && <Share edit={edit} onClose={() => share(false)} />}
    </Details>
  );
}

/** What was open of a rail before this: each has a panel of its own (frame/layout.tsx), which knows nothing of the one before. */
let last: string | undefined;

/** The page rail, or the one thing on it that is changed. */
export function RailPanel({ edit, card }: { edit: Editing; card: Card }) {
  const { screen, drawn, part } = edit;
  const rail = screen.pinned?.find((one) => one.id === card.id)?.rail ?? [];
  const own = partOf(screen, rail, part);
  const isPart = own !== undefined;
  // What was pressed in the panel is gone with what it was in, and the keys go on in what came.
  useLayoutEffect(() => {
    const before = last;
    last = isPart ? part : undefined;
    if (document.activeElement !== document.body) return;
    const to = isPart ? "[data-back]" : before && `[data-leads="${CSS.escape(before)}"]`;
    if (to) document.querySelector<HTMLElement>(to)?.focus();
  }, [isPart, part]);
  return (
    <FormProvider card={card} widget={undefined} drawn={drawn} pages={screen.pages}>
      {own ? <RailPart {...{ edit, card }} part={own} /> : <WholeRail {...{ edit, card }} />}
    </FormProvider>
  );
}

/** What is on it, and where it is. */
function WholeRail({ edit, card }: { edit: Editing; card: Card }) {
  const { file, screen, page, choose } = edit;
  const { id } = card;
  const wrong = wrongWith(edit, id);
  const item = screen.pinned?.find((one) => one.id === id);
  if (!item) return null;
  const { name = "" } = item;
  const kind = railTitle(item, screen);
  return (
    <Details
      title={titleOf(card, edit)}
      about={name && kind}
      help="pinned/the-page-rail"
      onClose={() => {
        document.querySelector<HTMLElement>(`button[data-card="${CSS.escape(id)}"]`)?.focus();
        choose(undefined);
      }}
    >
      {wrong.length > 0 && (
        <Group>
          <Note kind="alert">
            {wrong.map((words) => (
              <p key={words}>{words}</p>
            ))}
          </Note>
        </Group>
      )}
      <State edit={edit} card={card} />
      {isBare(item, screen.pages, page) && (
        <Group>
          <Note>
            <p>
              {`${page.title} is in no group, so this rail isn't there now. To make a group, pull a page onto another one in the row of pages, or choose Put in a group in its menu.`}
            </p>
          </Note>
        </Group>
      )}
      <RailItems edit={edit} id={id} />
      <RailLook edit={edit} item={item} />
      <Group>
        <Line isWide label="Name">
          <Draft
            value={name}
            placeholder={kind}
            maxLength={LONGEST}
            wrong={() => undefined}
            onValue={(next) =>
              file.change(
                onItem(id, (now) => put(now, "name", next || undefined)),
                { as: `${id} name`, isTyped: true },
              )
            }
          />
        </Line>
      </Group>
      <Where edit={edit} id={id} />
    </Details>
  );
}
