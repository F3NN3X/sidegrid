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
import { LONGEST_TITLE } from "../pages/changes.ts";
import { GroupPages, InGroup } from "../pages/group-panel.tsx";
import { NoWay } from "../pages/no-way.tsx";
import { OnPage } from "../pinned/panel.tsx";
import { onPage, put, setGrid, setSpacing, takenBy } from "./changes.ts";
import { CommonConnection } from "./common-connection.tsx";
import styles from "./shown.module.css";

/** What a grid has when it doesn't say, and the most of each. */
const USUAL = 8;
/** Both spaces at once. */
const SPACING = [
  { value: "compact", title: "Compact", gap: 4, pad: 4 },
  { value: "standard", title: "Standard", gap: USUAL, pad: USUAL },
  { value: "spacious", title: "Spacious", gap: 16, pad: 16 },
  { value: "edge", title: "To the screen edge", gap: USUAL, pad: 0 },
] as const;
const CUSTOM = { value: "custom", title: "Custom" };
const MOST = { columns: 96, rows: 96, gap: 60, pad: 200 };

/** With no card chosen it is about the page, and the grid that all pages of the screen have. */
export function PagePanel({ edit }: { edit: Editing }) {
  const { file, screen, page } = edit;
  const { id, title, icon, cards } = page;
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
  const { gap = USUAL, pad = USUAL } = screen.grid;
  const spacing = SPACING.find((one) => one.gap === gap && one.pad === pad);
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
            wrong={(typed) => (typed.trim() ? undefined : "Enter a page name.")}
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
        <InGroup edit={edit} />
        {cards.length > 0 && <Tip name="choose">Select a widget to edit it, and drag it to move it.</Tip>}
      </Group>
      <GroupPages edit={edit} />
      <CommonConnection edit={edit} cards={cards} />
      <Group title="Automatic display">
        {isEditor ? (
          <small className={styles.none}>{ONLY_HERE}</small>
        ) : (
          <>
            <Rules key={id} {...{ id: edit.id, file, screen, is: edit.is, drawn: edit.drawn }} only={id} />
            <Buttons>
              <Button onClick={() => go("rules", "pages", edit.id)}>Screen rules</Button>
            </Buttons>
          </>
        )}
      </Group>
      <BackgroundGroup edit={edit} />
      <OnPage edit={edit} title="Pinned on every page" />
      <Group title="Screen grid">
        {grid("columns", "Columns", taken.columns)}
        {grid("rows", "Rows", taken.rows)}
        {isUsed && (
          <small className={styles.none}>
            {`Widgets take ${taken.columns} columns and ${taken.rows} rows, so there can't be fewer.`}
          </small>
        )}
        <Line label="Spacing" isWide>
          <Choice
            value={spacing?.value ?? CUSTOM.value}
            options={spacing ? SPACING : [...SPACING, CUSTOM]}
            onChange={({ target }) => {
              const next = SPACING.find(({ value }) => value === target.value);
              if (next) file.change(setSpacing(next));
            }}
          />
        </Line>
        {grid("gap", "Widget gap (px)", 0)}
        {grid("pad", "Page margins (px)", 0)}
      </Group>
    </Details>
  );
}
