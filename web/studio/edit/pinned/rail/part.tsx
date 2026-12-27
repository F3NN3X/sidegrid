// One thing on the rail, in a panel of its own: the same as is pressed on the canvas or in the list of the rail.
import { pageOver } from "../../../../engine/grid/together.ts";
import type { Card, Page, RailItem, RailKey, RailPages, RailWidget } from "../../../../formats/types.ts";
import { Button, Buttons } from "../../../../ui/button.tsx";
import { Details, Group } from "../../../../ui/details.tsx";
import { Segments } from "../../../../ui/segments.tsx";
import { Switch } from "../../../../ui/switch.tsx";
import { put } from "../../../files/fields.ts";
import { Draft } from "../../../form/draft.tsx";
import { Line } from "../../../form/line.tsx";
import { go } from "../../../frame/address.ts";
import { ConditionChooser } from "../../../pick/condition/condition.tsx";
import { IconChoice } from "../../../pick/icon/icon.tsx";
import { onPage } from "../../card/changes.ts";
import { type Editing, titleOf } from "../../editing.ts";
import { LONGEST_TITLE, railPage, renamePage } from "../../pages/changes.ts";
import {
  ALL_PAGES,
  isKey,
  isPages,
  isWidget,
  knownBy,
  markPage,
  onOne,
  pagesTitle,
  type partOf,
  withoutPart,
} from "./changes.ts";
import { KeyFields } from "./key.tsx";
import { Look, type SetOne } from "./look.tsx";
import styles from "./rail.module.css";
import { WidgetFields } from "./widget.tsx";

const WHICH = [
  { value: "all", title: "All pages" },
  { value: "together", title: "Those of the group" },
] as const;

/** The key of a page. Its name and icon are those of the page, wherever that is shown. */
function PageKey({ edit, rail, page }: { edit: Editing; rail: string; page: Page }) {
  const { file, choose, toPart } = edit;
  const { id, title, icon, badge } = page;
  const isOn = page.rail !== false;
  const toPage = () => {
    go("edit", edit.id, id);
    choose(undefined);
  };
  return (
    <>
      <Group>
        <Line isWide label="Name">
          <Draft
            value={title}
            maxLength={LONGEST_TITLE}
            wrong={(typed) => (typed.trim() ? undefined : "A page has a name.")}
            onValue={(next) => file.change(renamePage(id, next), { as: `${id} title`, isTyped: true })}
          />
        </Line>
        <Line isWide label="Icon">
          <IconChoice
            value={icon ?? ""}
            none="None"
            letters={title}
            onValue={(next, isTyped) =>
              file.change(
                onPage(id, (now) => put(now, "icon", next || undefined)),
                { as: isTyped ? `${id} icon` : undefined, isTyped },
              )
            }
          />
        </Line>
        <Line label={pageOver(page, edit.screen.pages) ? "In the group's keys" : "On the rail"}>
          <Switch checked={isOn} onChange={({ target }) => file.change(railPage(id, target.checked))} />
        </Line>
        {isOn && (
          <Line isTall label="A mark while">
            <ConditionChooser
              value={badge}
              none={`${title} has no mark.`}
              onChange={(change, how) =>
                file.change(markPage(id, change), { ...how, as: how?.as && `${id} badge ${how.as}` })
              }
            />
          </Line>
        )}
      </Group>
      <Group>
        <small className={styles.about}>
          The shape of the keys, and whether their names are shown, is the same for all pages.
        </small>
        <Buttons>
          <Button onClick={() => toPart(rail, ALL_PAGES)}>How all of them look</Button>
          <Button onClick={toPage}>Go to the page</Button>
        </Buttons>
      </Group>
    </>
  );
}

/** What is told of one of them, and what can be changed in it. */
function About({ edit, rail, item }: { edit: Editing; rail: string; item: RailItem }) {
  const { file } = edit;
  const setOne =
    <T extends RailItem>(item: T): SetOne<T> =>
    (change, how) =>
      file.change(onOne(rail, knownBy(item), change), { ...how, as: how?.as && `${rail} ${knownBy(item)} ${how.as}` });
  if (isKey(item)) return <KeyFields item={item} setOne={setOne<RailKey>(item)} />;
  if (isWidget(item)) return <WidgetFields edit={edit} item={item} setOne={setOne<RailWidget>(item)} />;
  if (!isPages(item)) return null;
  return (
    <>
      <small className={styles.about}>
        {item.which === "together"
          ? "Each page of the group that is shown has a key here. A page in no group has none."
          : "Each page has a key here, in the order over the page, and of a group only its first one. A new one gets its own by itself."}
      </small>
      <Line isTall label="Which pages">
        <Segments
          options={WHICH}
          value={item.which ?? "all"}
          onValue={(next) => setOne<RailPages>(item)((now) => put(now, "which", next === "all" ? undefined : next))}
        />
      </Line>
      <Look item={item} setOne={setOne<RailPages>(item)} />
    </>
  );
}

interface Props {
  edit: Editing;
  /** The rail, as a card. */
  card: Card;
  part: NonNullable<ReturnType<typeof partOf>>;
}

export function RailPart({ edit, card, part }: Props) {
  const { file, screen, toPart, choose } = edit;
  const { id } = card;
  const { page, item } = "page" in part ? { page: part.page, item: undefined } : { page: undefined, item: part.item };
  const title =
    page?.title ??
    (item &&
      (isKey(item)
        ? item.title
        : isWidget(item)
          ? titleOf(item as unknown as Card, edit)
          : isPages(item)
            ? pagesTitle(item)
            : "")) ??
    "";
  const rail = titleOf(card, edit);
  const remove = () => {
    if (!item) return;
    file.change(withoutPart(id, knownBy(item)));
    toPart(id);
  };
  const isLast = screen.pinned?.find((one) => one.id === id)?.rail?.length === 1;
  return (
    <Details
      title={title}
      about={page ? "Page, on the rail" : item && isKey(item) ? "Key, on the rail" : "On the rail"}
      help="pinned/the-page-rail"
      back={{ title: rail, onBack: () => toPart(id) }}
      onClose={() => choose(undefined)}
    >
      {page && <PageKey key={page.id} {...{ edit, page }} rail={id} />}
      {item && (
        <Group key={knownBy(item)}>
          <About {...{ edit, item }} rail={id} />
        </Group>
      )}
      {item && !isPages(item) && (
        <Group>
          <Buttons>
            <Button icon="trash" disabled={isLast} onClick={remove}>
              Remove from the rail
            </Button>
          </Buttons>
        </Group>
      )}
    </Details>
  );
}
