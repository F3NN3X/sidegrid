// What is on the rail, as a list in its order: from the top, or from the left.
import { useCallback, useState } from "react";
import { pagesUnder } from "../../../../engine/grid/together.ts";
import type { Look } from "../../../../engine/values/readers.ts";
import type { Card, Page, RailItem, RailPages } from "../../../../formats/types.ts";
import { Button } from "../../../../ui/button.tsx";
import { Group } from "../../../../ui/details.tsx";
import { Icon } from "../../../../ui/icon.tsx";
import { MenuButton, type MenuItem } from "../../../../ui/menu.tsx";
import { useFormAround, useRead } from "../../../form/around.tsx";
import { rowsOf } from "../../../form/choice.tsx";
import { Ordered } from "../../../form/ordered.tsx";
import { actionInWords } from "../../../form/words.ts";
import { IconSign } from "../../../pick/icon/icon.tsx";
import { type Editing, titleOf } from "../../editing.ts";
import { listed, railPage } from "../../pages/changes.ts";
import { keysWith } from "../../pages/groups.ts";
import { othersOf } from "../share.tsx";
import { addTo, inOrder, isKey, isPages, isWidget, knownBy, MOST, onRail, pagePart, pagesTitle } from "./changes.ts";
import styles from "./rail.module.css";
import { newKey, readyFor } from "./ready.ts";
import { ChooseWidget } from "./widget.tsx";

/** One that was changed in its place is the same one. */
const isChanged = (before: unknown, now: unknown) => knownBy(before as RailItem) === knownBy(now as RailItem);

function useInputs() {
  const { names } = useFormAround();
  const read = useCallback((look: Look) => rowsOf(names, "audio.inputs", look) ?? [], [names]);
  return useRead(read).map(({ value, title }) => ({ value: String(value), title }));
}

/** Something more for the rail: a key, a widget, a space, or one that is ready-made. */
function Add({ edit, rail, onAdd }: { edit: Editing; rail: readonly RailItem[]; onAdd: (one: RailItem) => void }) {
  const { id, screen, page } = edit;
  const [isChoosing, choose] = useState(false);
  const inputs = useInputs();
  const screens = [{ id, doc: screen }, ...othersOf(edit)]
    .map(({ id, doc }) => ({ value: `mine/${id}`, title: doc.title }))
    .sort((a, b) => a.title.localeCompare(b.title));
  const items: MenuItem[] = [
    ...(rail.some(isPages)
      ? []
      : [
          { id: "pages", title: "Pages", onChoose: () => onAdd({ pages: true }) },
          {
            id: "together",
            title: "Pages in group",
            onChoose: () => onAdd({ pages: true, which: "together" }),
          },
        ]),
    { id: "key", title: "Button", onChoose: () => onAdd(newKey(page.id)) },
    { id: "widget", title: "A widget…", onChoose: () => choose(true) },
    { id: "space", title: "Spacer", onChoose: () => onAdd({ space: true }) },
    "line",
    ...readyFor({ screen, page: page.id, inputs, screens }).map(({ title, item }) => ({
      // Not its place: with one more microphone each would stand for the one before it.
      id: `ready ${JSON.stringify(item)}`,
      title,
      onChoose: () => onAdd(item),
    })),
  ];
  return (
    <>
      <MenuButton icon="plus" label="Add to the rail" items={items}>
        Add to the rail
      </MenuButton>
      {isChoosing && (
        <ChooseWidget
          edit={edit}
          onChoose={(one) => {
            choose(false);
            onAdd(one);
          }}
          onClose={() => choose(false)}
        />
      )}
    </>
  );
}

const hasMark = ({ rail, badge }: Page, isIn: boolean) =>
  rail === false ? (isIn ? "No group button" : "Not on the rail") : badge === undefined ? undefined : "Badge enabled";

/** The key of each page, under what all of them have in common. Those `under` a page stand a step in below it. */
function PageKeys({ edit, id, under }: { edit: Editing; id: string; under?: Page }) {
  const { file, screen, toPart } = edit;
  return (
    <div className={styles.keys}>
      <Ordered
        label={under ? `Pages in group ${under.title}` : "Pages"}
        items={listed(screen.pages, under?.id)}
        nameOf={(page) => (page as Page).id}
        say={(one) => {
          const page = one as Page;
          return {
            id: pagePart(page.id),
            title: page.title,
            about: hasMark(page, under !== undefined),
            sign: <IconSign icon={page.icon ?? { letters: page.title.slice(0, 1) }} />,
          };
        }}
        onOpen={(page) => toPart(id, pagePart((page as Page).id))}
        more={(one) => {
          const { id, title, rail } = one as Page;
          const isOn = rail !== false;
          const where = keysWith(one as Page, screen.pages);
          return (
            <Button
              kind="bare"
              className={styles.eye}
              icon={isOn ? "eye" : "eye-off"}
              tip={isOn ? `Hide from ${where}` : `Show in ${where}`}
              aria-label={under ? `${title} in the group's keys` : `${title} on the rail`}
              aria-pressed={isOn}
              onClick={() => file.change(railPage(id, !isOn))}
            />
          );
        }}
        under={(one) =>
          pagesUnder(one as Page, screen.pages).length > 0 && <PageKeys {...{ edit, id }} under={one as Page} />
        }
        areKept
        onChange={(change) => file.change(inOrder(change, under?.id))}
      />
    </div>
  );
}

/** Everything on a rail, in a FormProvider for it. A press on one leads to its own panel (part.tsx). */
export function RailItems({ edit, id }: { edit: Editing; id: string }) {
  const { file, screen, toPart } = edit;
  const around = useFormAround();
  const rail = screen.pinned?.find((one) => one.id === id)?.rail ?? [];
  const say = (one: unknown) => {
    const item = one as RailItem;
    const id = knownBy(item);
    if (isPages(item))
      return {
        id,
        title: pagesTitle(item),
        about: item.which === "together" ? undefined : "Button appearance",
        sign: <Icon name="screens" />,
      };
    if (isKey(item))
      return { id, title: item.title, about: actionInWords(item.tap, around), sign: <IconSign icon={item.icon} /> };
    if (isWidget(item))
      return { id, title: titleOf(item as unknown as Card, edit), about: "Widget", sign: <Icon name="widgets" /> };
    return { title: "Space", about: "Pushes the rest to the end" };
  };
  const add = (one: RailItem) => {
    const had = rail.length;
    file.change(addTo(id, one));
    const now = file.state().doc?.pinned?.find((item) => item.id === id)?.rail ?? [];
    const made = now.length > had ? now.at(-1) : undefined;
    if (made && !("space" in made)) toPart(id, knownBy(made));
  };
  return (
    <Group title="Rail contents">
      <Ordered
        label="Rail contents"
        items={rail}
        {...{ say, isChanged }}
        onOpen={(one) => toPart(id, knownBy(one as RailItem))}
        opens={(one) => !("space" in (one as RailItem))}
        under={(one) =>
          isPages(one as RailItem) && (one as RailPages).which !== "together" && <PageKeys edit={edit} id={id} />
        }
        // One has to be there. Without any there is no rail.
        least={1}
        onChange={(change) => file.change(onRail(id, change))}
      >
        {() => rail.length < MOST && <Add edit={edit} rail={rail} onAdd={add} />}
      </Ordered>
    </Group>
  );
}
