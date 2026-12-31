import { useState } from "react";
import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import type { Page } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { Line } from "../../form/line.tsx";
import type { Editing } from "../editing.ts";
import { railOf } from "../pinned/items.ts";
import ticks from "../several/like-question.module.css";
import { listed } from "./changes.ts";
import { choosePages } from "./grouping.ts";
import styles from "./groups.module.css";
import { firstOf, isFirst, isGrouped, setGroup } from "./groups.ts";

interface Props {
  edit: Editing;
  /** The page it is asked about. */
  page: Page;
  /** `isDone`: the pages are in the group now, and not only as they were. */
  onClose: (isDone: boolean) => void;
}

/** Which pages are in a group, several at once. A page in no group begins with the first one there is, or else with one of its own. */
export function ChoosePages({ edit, page, onClose }: Props) {
  const { screen } = edit;
  const { pages } = screen;
  const tops = listed(pages);
  const groups = tops.filter((one) => isFirst(one, pages));
  const begin = isGrouped(page, pages) ? firstOf(page, pages) : (groups[0] ?? page);
  /** With the page it is asked about in it. */
  const inIt = (first: string) => [
    ...listed(pages, first).map(({ id }) => id),
    ...(page.id === first || pageOver(page, pages)?.id === first ? [] : [page.id]),
  ];
  const [first, setFirst] = useState(begin.id);
  const [chosen, setChosen] = useState<readonly string[]>(() => inIt(begin.id));
  const top = pages.find(({ id }) => id === first) ?? begin;
  const isNew = !isFirst(top, pages);
  const others = [
    ...groups,
    ...[page, ...tops].filter((one, i, all) => all.indexOf(one) === i && !groups.includes(one)),
  ];
  const options = others
    .filter((one) => !pageOver(one, pages))
    .map((one) => ({
      value: one.id,
      title: isFirst(one, pages) ? `The group ${one.title}` : `A new group with ${one.title} first`,
    }));
  const rail = railOf(screen);
  const hasRail = rail && !rail.off;
  const next = setGroup(first, chosen)(screen);
  const about = (one: Page): string | undefined => {
    const over = pageOver(one, pages);
    const isIn = chosen.includes(one.id);
    if (over?.id === first) return isIn ? undefined : "Leaves group";
    if (over) return `In the group ${over.title} now`;
    const { length } = pagesUnder(one, pages);
    return length === 0 ? undefined : `With the ${length === 1 ? "page" : `${length} pages`} of its group`;
  };
  return (
    <Dialog
      title={isGrouped(page, pages) ? "Pages in group" : "Add to group"}
      help="pinned/groups-of-pages"
      onClose={() => onClose(false)}
      foot={
        <>
          <Button onClick={() => onClose(false)}>Cancel</Button>
          <Button
            kind="main"
            disabled={!next || next === screen}
            onClick={() => onClose(choosePages(edit, first, chosen))}
          >
            {isNew ? "Create group" : "Edit group"}
          </Button>
        </>
      }
    >
      <Line isTall label="Group">
        <Choice
          options={options}
          value={first}
          onChange={({ target }) => {
            setFirst(target.value);
            setChosen(inIt(target.value));
          }}
        />
      </Line>
      <fieldset className={ticks.all}>
        <legend>{`Together with ${top.title}`}</legend>
        {pages
          .filter(({ id }) => id !== first)
          .map((one) => {
            // One that is under a page that comes goes along with it.
            const over = pageOver(one, pages);
            const isAlong = over !== undefined && over.id !== first && chosen.includes(over.id);
            const words = isAlong ? `Comes with ${over.title}` : about(one);
            return (
              <Tick
                key={one.id}
                checked={isAlong || chosen.includes(one.id)}
                disabled={isAlong}
                onChange={({ target }) =>
                  setChosen((now) => (target.checked ? [...now, one.id] : now.filter((id) => id !== one.id)))
                }
              >
                <span className={ticks.name}>
                  {one.title}
                  {words && <small>{words}</small>}
                </span>
              </Tick>
            );
          })}
      </fieldset>
      <p className={styles.about}>
        {`${top.title} is the first page, and gives the group its name. ${hasRail ? "On the page rail only that page has a button, and the group has" : "The group has"} buttons of its own to switch between its pages.`}
      </p>
    </Dialog>
  );
}
