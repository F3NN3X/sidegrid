import { useState } from "react";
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
import { floats, layerCards } from "./items.ts";
import styles from "./pinned.module.css";
import { RailItems } from "./rail/items.tsx";
import { othersOf, Share } from "./share.tsx";
import { Where } from "./where.tsx";

/** As long as the studio's own name for something can be. */
const LONGEST = 40;

/** Whether the page that is shown has what stays on every page. */
export function OnPage({ edit, title }: { edit: Editing; title: string }) {
  const { file, screen, page, isLayer, toLayer } = edit;
  const { island, pinned = [] } = screen;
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

/** The page rail: what is on it, and where it is. */
export function RailPanel({ edit, card }: { edit: Editing; card: Card }) {
  const { file, screen, drawn, choose } = edit;
  const { id } = card;
  const wrong = wrongWith(edit, id);
  const name = screen.pinned?.find((one) => one.id === id)?.name ?? "";
  return (
    <Details
      title={titleOf(card, edit)}
      about="Page rail"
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
      <Group>
        <Line isWide label="Name">
          <Draft
            value={name}
            placeholder="Page rail"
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
      <FormProvider card={card} widget={undefined} drawn={drawn} pages={screen.pages}>
        <RailItems edit={edit} id={id} />
      </FormProvider>
      <Where edit={edit} id={id} />
    </Details>
  );
}
