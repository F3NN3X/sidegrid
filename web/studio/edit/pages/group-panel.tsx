// What the panel of a page says of its group: which one it is in, or as its first page what is in it and where its keys are.
import { useState } from "react";
import { pageOver } from "../../../engine/grid/together.ts";
import type { Page } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Group } from "../../../ui/details.tsx";
import { Line } from "../../form/line.tsx";
import { Ordered } from "../../form/ordered.tsx";
import { IconSign } from "../../pick/icon/icon.tsx";
import type { Editing } from "../editing.ts";
import { ON } from "../pinned/commands.ts";
import { railOf } from "../pinned/items.ts";
import { inOrder } from "../pinned/rail/changes.ts";
import { listed, MOST_PAGES, railPage } from "./changes.ts";
import { ChoosePages } from "./choose.tsx";
import { newInGroup, putIn, takeOutOf } from "./grouping.ts";
import styles from "./groups.module.css";
import { groupRailOf, isFirst, keysAt } from "./groups.ts";
import { KeysPlace, sharedWords } from "./keys-note.tsx";

const NONE = { value: "", title: "None" };

/** The group a page is in, as a choice. The first page of one has its pages instead, see below. */
export function InGroup({ edit }: { edit: Editing }) {
  const { screen, page, show } = edit;
  const { pages } = screen;
  const over = pageOver(page, pages);
  if (pages.length < 2 || isFirst(page, pages)) return null;
  const at = keysAt(screen);
  const hint = !over
    ? "Pages in a group have keys to switch between them."
    : at === "none"
      ? `There are no keys to switch between the pages of the group. Where they are is with its first page, ${over.title}.`
      : page.rail === false
        ? `It has no key in the group, whose keys are ${at ? ON[at] : "on the page"}. A swipe still comes to it.`
        : `Its key is with those of the group, ${at ? ON[at] : "on the page"}.`;
  const tops = listed(pages).filter(({ id }) => id !== page.id);
  return (
    <>
      <Line isWide label="Group" hint={hint}>
        <Choice
          options={[NONE, ...tops.map(({ id, title }) => ({ value: id, title }))]}
          value={over?.id ?? NONE.value}
          onChange={({ target }) =>
            target.value === NONE.value ? takeOutOf(edit, [page.id]) : putIn(edit, [page.id], target.value)
          }
        />
      </Line>
      {over && (
        <Buttons>
          <Button onClick={() => show(over.id)}>{`Show the group ${over.title}`}</Button>
        </Buttons>
      )}
    </>
  );
}

/** The pages of the group that this page is the first of. */
export function GroupPages({ edit }: { edit: Editing }) {
  const { file, screen, page, show, toPart } = edit;
  const [isChoosing, choose] = useState(false);
  if (!isFirst(page, screen.pages)) return null;
  const under = listed(screen.pages, page.id);
  const [rail, pageRail] = [groupRailOf(screen), railOf(screen)];
  return (
    <Group title="Pages of the group" help="pinned/groups-of-pages">
      <small className={styles.about}>
        {`${page.title} is the first page, and gives the group its name${pageRail && !pageRail.off ? " and its key on the page rail" : ""}. With it are:`}
      </small>
      <Ordered
        label={`Pages of the group ${page.title}`}
        items={under}
        nameOf={(one) => (one as Page).id}
        say={(one) => {
          const { id, title, icon, rail } = one as Page;
          const about = rail === false ? "No key in the group" : undefined;
          return { id, title, about, sign: <IconSign icon={icon ?? { letters: title.slice(0, 1) }} /> };
        }}
        onOpen={(one) => show((one as Page).id)}
        more={(one) => {
          const { id, title, rail } = one as Page;
          const isOn = rail !== false;
          return (
            <Button
              kind="bare"
              className={styles.eye}
              icon={isOn ? "eye" : "eye-off"}
              tip={isOn ? "Hide from the group's keys" : "Show in the group's keys"}
              aria-label={`${title} in the group's keys`}
              aria-pressed={isOn}
              onClick={() => file.change(railPage(id, !isOn))}
            />
          );
        }}
        away="Take out"
        onChange={(change) => {
          const next = change(under);
          const gone = Array.isArray(next) ? under.filter((one) => !next.includes(one)) : [];
          if (gone.length > 0)
            takeOutOf(
              edit,
              gone.map(({ id }) => id),
            );
          else file.change(inOrder(change, page.id));
        }}
      />
      <Buttons>
        <Button icon="plus" disabled={screen.pages.length >= MOST_PAGES} onClick={() => newInGroup(edit, page)}>
          New page in this group
        </Button>
        <Button onClick={() => choose(true)}>Choose its pages…</Button>
      </Buttons>
      <Line isTall label="Keys to switch between them" hint={sharedWords(screen)}>
        <KeysPlace edit={edit} />
      </Line>
      {rail && !rail.off && (
        <Buttons>
          <Button onClick={() => toPart(rail.id)}>Change these keys</Button>
        </Buttons>
      )}
      {isChoosing && <ChoosePages edit={edit} page={page} onClose={() => choose(false)} />}
    </Group>
  );
}
