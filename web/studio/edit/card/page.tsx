import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import type { Screen } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { isEditor, ONLY_HERE } from "../../editor.ts";
import { Draft } from "../../form/draft.tsx";
import { Line } from "../../form/line.tsx";
import { go } from "../../frame/address.ts";
import { Tip } from "../../frame/tip.tsx";
import { IconChoice } from "../../pick/icon/icon.tsx";
import { Rules } from "../../pick/rules/rules.tsx";
import { BackgroundGroup } from "../background/panel.tsx";
import type { Editing } from "../editing.ts";
import { LONGEST_TITLE, listed, setUnder } from "../pages/changes.ts";
import { NoWay } from "../pages/no-way.tsx";
import { firstRailOf, hasPages, isOn } from "../pinned/items.ts";
import { OnPage } from "../pinned/panel.tsx";
import { onPage, put, setGrid, takenBy } from "./changes.ts";
import { CommonConnection } from "./common-connection.tsx";
import styles from "./shown.module.css";

/** What a grid has when it doesn't say, and the most of each. */
const USUAL = 8;
const MOST = { columns: 96, rows: 96, gap: 60, pad: 200 };

const NONE = { value: "", title: "None" };

/** With no card chosen it is about the page, and the grid that all pages of the screen have. */
export function PagePanel({ edit }: { edit: Editing }) {
  const { file, screen, page } = edit;
  const { id, title, icon, cards } = page;
  const [over, has] = [pageOver(page, screen.pages), pagesUnder(page, screen.pages)];
  const tops = listed(screen.pages).filter((one) => one.id !== id);
  const hasKey = screen.pinned?.some((item) => hasPages(item, "together") && isOn(item, id));
  const pinning = screen.pinned?.length ? "Change what is pinned" : "Pin something to every page";
  const rails = firstRailOf(screen) ? "Second rail" : "Page rail, and after it Second rail";
  const taken = takenBy(screen);
  const isUsed = taken.columns > 1 || taken.rows > 1;
  const grid = (key: keyof Screen["grid"], label: string, min: number) => (
    <Line label={label} onReset={reset(key)}>
      <NumberField
        value={screen.grid[key] ?? USUAL}
        min={min}
        max={MOST[key]}
        // There is no half a column, and nobody sees half a px.
        onValue={(value) => value !== undefined && file.change(setGrid(key, Math.round(value)), { as: `grid ${key}` })}
      />
    </Line>
  );
  const reset = (key: keyof Screen["grid"]) =>
    key === "columns" || key === "rows" || (screen.grid[key] ?? USUAL) === USUAL
      ? undefined
      : () => file.change(setGrid(key, undefined));
  return (
    <Details title={title} about={`Page, ${cards.length} ${cards.length === 1 ? "widget" : "widgets"}`}>
      <Group>
        {!isEditor && <NoWay edit={edit} />}
        <Line isWide label="Name">
          <Draft
            value={title}
            maxLength={LONGEST_TITLE}
            wrong={(typed) => (typed.trim() ? undefined : "A page has a name.")}
            onValue={(next) =>
              file.change(
                onPage(id, (now) => ({ ...now, title: next })),
                { as: `${id} title`, isTyped: true },
              )
            }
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
        {screen.pages.length > 1 && (
          <Line
            label="Belongs to"
            isWide
            hint={
              has.length > 0
                ? `${has.map((one) => one.title).join(", ")} ${has.length === 1 ? "belongs" : "belong"} to this page, so it can't be under another one.`
                : over &&
                  (hasKey
                    ? `It has no key on the page rail, and that of ${over.title} is marked while it is shown.`
                    : `No rail shows the pages that belong together, so this page has no key. To give it one, press ${pinning} below, then Add, and choose ${rails}.`)
            }
          >
            <Choice
              options={[NONE, ...tops.map(({ id, title }) => ({ value: id, title }))]}
              value={over?.id ?? NONE.value}
              disabled={has.length > 0}
              onChange={({ target }) => file.change(setUnder(id, target.value || undefined))}
            />
          </Line>
        )}
        {cards.length > 0 && <Tip name="choose">Choose a widget on the page to change it.</Tip>}
      </Group>
      <CommonConnection edit={edit} cards={cards} />
      <Group title="Shown by itself">
        {isEditor ? (
          <small className={styles.none}>{ONLY_HERE}</small>
        ) : (
          <>
            <Rules key={id} {...{ id: edit.id, file, screen, is: edit.is, drawn: edit.drawn }} only={id} />
            <Buttons>
              <Button onClick={() => go("rules", "pages", edit.id)}>All rules of the screen</Button>
            </Buttons>
          </>
        )}
      </Group>
      <BackgroundGroup edit={edit} />
      <OnPage edit={edit} title="Pinned on every page" />
      <Group title="Grid of the whole screen">
        {grid("columns", "Columns", taken.columns)}
        {grid("rows", "Rows", taken.rows)}
        {isUsed && (
          <small className={styles.none}>
            {`Widgets take ${taken.columns} columns and ${taken.rows} rows, so there can't be fewer.`}
          </small>
        )}
        {grid("gap", "Between widgets, in px", 0)}
        {grid("pad", "Round the page, in px", 0)}
      </Group>
    </Details>
  );
}
