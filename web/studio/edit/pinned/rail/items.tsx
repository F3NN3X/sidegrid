// What is on the rail, as a list in its order: from the top, or from the left.
import { useCallback, useState } from "react";
import type { Look } from "../../../../engine/values/readers.ts";
import type { RailItem, RailKey, RailPages, RailWidget } from "../../../../formats/types.ts";
import { Group } from "../../../../ui/details.tsx";
import { MenuButton, type MenuItem } from "../../../../ui/menu.tsx";
import { useFormAround, useRead } from "../../../form/around.tsx";
import { rowsOf } from "../../../form/choice.tsx";
import { Ordered } from "../../../form/ordered.tsx";
import { actionInWords } from "../../../form/words.ts";
import { type Editing, titleOf } from "../../editing.ts";
import { othersOf } from "../share.tsx";
import { addTo, isKey, isPages, isWidget, knownBy, MOST, onOne, onRail } from "./changes.ts";
import { KeyFields } from "./key.tsx";
import type { SetOne } from "./look.tsx";
import { PagesFields } from "./pages.tsx";
import styles from "./rail.module.css";
import { newKey, readyFor } from "./ready.ts";
import { ChooseWidget, WidgetFields } from "./widget.tsx";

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
    ...(rail.some(isPages) ? [] : [{ id: "pages", title: "The pages", onChoose: () => onAdd({ pages: true }) }]),
    { id: "key", title: "A key", onChoose: () => onAdd(newKey(page.id)) },
    { id: "widget", title: "A widget…", onChoose: () => choose(true) },
    { id: "space", title: "A space", onChoose: () => onAdd({ space: true }) },
    "line",
    ...readyFor({ screen, page: page.id, inputs, screens }).map(({ title, item }, i) => ({
      id: `ready ${i}`,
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

/** Everything on a rail, in a FormProvider for it. */
export function RailItems({ edit, id }: { edit: Editing; id: string }) {
  const { file, screen } = edit;
  const around = useFormAround();
  const rail = screen.pinned?.find((one) => one.id === id)?.rail ?? [];
  const setOne =
    <T extends RailItem>(item: T): SetOne<T> =>
    (change, how) =>
      file.change(onOne(id, knownBy(item), change), { ...how, as: how?.as && `${id} ${knownBy(item)} ${how.as}` });
  const say = (one: unknown) => {
    const item = one as RailItem;
    if (isPages(item)) {
      const hidden = screen.pages.filter((page) => page.rail === false).length;
      return { title: "The pages", about: hidden === 0 ? "All of them" : `${hidden} not shown` };
    }
    if (isKey(item)) return { title: item.title, about: actionInWords(item.tap, around) };
    if (isWidget(item))
      return { title: titleOf(item as unknown as Parameters<typeof titleOf>[0], edit), about: "Widget" };
    return { title: "Space", about: "What follows is at the end" };
  };
  const inside = (one: unknown) => {
    const item = one as RailItem;
    if (isPages(item)) return <PagesFields edit={edit} item={item} setOne={setOne<RailPages>(item)} />;
    if (isKey(item)) return <KeyFields item={item} setOne={setOne<RailKey>(item)} />;
    if (isWidget(item)) return <WidgetFields edit={edit} item={item} setOne={setOne<RailWidget>(item)} />;
    return <small className={styles.about}>With several of them, the room is shared among them.</small>;
  };
  return (
    <Group title="What is on it">
      <Ordered
        label="What is on the rail"
        items={rail}
        {...{ say, isChanged, inside }}
        // One has to be there. Without any there is no rail.
        least={1}
        onChange={(change) => file.change(onRail(id, change))}
      >
        {(open) =>
          rail.length < MOST && (
            <Add
              edit={edit}
              rail={rail}
              onAdd={(one) => {
                file.change(addTo(id, one));
                if (!("space" in one)) open();
              }}
            />
          )
        }
      </Ordered>
    </Group>
  );
}
