import type { Pinned } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch, Tick } from "../../../ui/switch.tsx";
import type { Change } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { Line } from "../../form/line.tsx";
import { say } from "../../frame/messages.tsx";
import type { Editing } from "../editing.ts";
import { onItem, setFloats, setPages } from "./changes.ts";
import { ON, putWhere, whyNot } from "./commands.ts";
import { sizeOf } from "./edges.ts";
import { EDGES, type Edge, floats, limitsOf, underIsland } from "./items.ts";
import styles from "./pinned.module.css";

const PLACE = "place";
const PLACES = [...EDGES, { value: PLACE, title: "In place" }] as const;
const MODES = [
  { value: "room", title: "Make room" },
  { value: "float", title: "Float on top" },
] as const;
const SHOWN = [
  { value: "all", title: "All pages" },
  { value: "some", title: "Some pages" },
] as const;
/** As far from its edge as it can be, in px. */
const FAR = 96;

/** Where something pinned is, how it lies with the page, and on which pages it is. */
export function Where({ edit, id }: { edit: Editing; id: string }) {
  const { file, screen, page } = edit;
  const item = screen.pinned?.find((one) => one.id === id);
  if (!item) return null;
  const { edge, size, inset = 0, drawer, pages, at } = item;
  const isOver = floats(item);
  const change = (does: Change<Pick<Editing, "screen">["screen"]>, next: Pinned, as?: string) => {
    const before = file.state().doc;
    file.change(does, { as: as && `${id} ${as}` });
    if (file.state().doc !== before) return;
    const why = whyNot(
      { ...edit, screen: { ...screen, pinned: screen.pinned?.map((one) => (one === item ? next : one)) } },
      next,
    );
    if (why) say(`${why}, so this stays as it is.`);
  };
  const onPages = (next: readonly string[] | undefined) =>
    change(setPages(id, next), put(item, "pages", next as Pinned["pages"]));
  const [least, most] = edge ? limitsOf(screen, edge) : [0, 0];
  const why = whyNot(edit, item);
  const island = underIsland(screen, item).length > 0;
  return (
    <Group title="Where it is">
      <Line isTall label="Pinned to">
        <Segments
          options={PLACES}
          value={edge ?? PLACE}
          onValue={(to) => to !== (edge ?? PLACE) && putWhere(edit, item, to === PLACE ? undefined : (to as Edge))}
        />
      </Line>
      <Line isTall label="The page">
        <Segments
          options={MODES}
          value={isOver ? "float" : "room"}
          onValue={(mode) => change(setFloats(id, mode === "float"), { ...item, mode })}
        />
      </Line>
      {edge && (
        <>
          <Line label={edge === "left" || edge === "right" ? "Width, in px" : "Height, in px"}>
            <NumberField
              value={size}
              min={least}
              max={most}
              onValue={(next) => next !== undefined && change(sizeOf(id, next), item, "size")}
            />
          </Line>
          <Line label="Gap to the edge, in px">
            <NumberField
              value={inset}
              min={0}
              max={FAR}
              onValue={(next = 0) =>
                change(
                  onItem(id, (now) => put(now, "inset", Math.round(next) || undefined)),
                  item,
                  "inset",
                )
              }
            />
          </Line>
          {isOver && (
            <Line label="Hidden until it's swiped in">
              <Switch
                checked={drawer === true}
                onChange={({ target }) =>
                  change(
                    onItem(id, (now) => put(now, "drawer", target.checked || undefined)),
                    item,
                  )
                }
              />
            </Line>
          )}
        </>
      )}
      <Line isTall label="Shown on">
        <Segments
          options={SHOWN}
          value={pages ? "some" : "all"}
          onValue={(next) => onPages(next === "all" ? undefined : (pages ?? [page.id]))}
        />
      </Line>
      {pages && (
        <div className={styles.pages}>
          {screen.pages.map((one) => {
            const isThere = pages.includes(one.id);
            return (
              <Tick
                key={one.id}
                checked={isThere}
                // One it has to be on.
                disabled={isThere && pages.length === 1}
                onChange={() => onPages(isThere ? pages.filter((on) => on !== one.id) : [...pages, one.id])}
              >
                {one.title}
              </Tick>
            );
          })}
        </div>
      )}
      {island && edge && (
        <Note>
          <p>{`The island is ${ON[edge]} too, and lies over this.`}</p>
        </Note>
      )}
      {why && (
        <Note kind="alert">
          <p>{`${why}, so one is under the other.`}</p>
          {at && !isOver && <Button onClick={() => change(setFloats(id, true), item)}>Float on top</Button>}
        </Note>
      )}
    </Group>
  );
}
