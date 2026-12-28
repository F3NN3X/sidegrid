import { useCallback } from "react";
import type { Card } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { same } from "../../files/parts.ts";
import { keysOf } from "../../frame/keys/list.ts";
import { CommonConnection } from "../card/common-connection.tsx";
import { Dress } from "../card/dress.tsx";
import type { SetCard } from "../card/panel.tsx";
import { Shape } from "../card/shape.tsx";
import { type Editing, nameOfAll } from "../editing.ts";
import { unpinHere } from "../pinned/commands.ts";
import { onCards } from "./changes.ts";
import { areAll, duplicate, hide, lock, remove } from "./commands.ts";
import { useCardMenu } from "./menu.tsx";
import styles from "./panel.module.css";

const LOOK = ["surface", "opacity", "scale", "effects"] as const satisfies (keyof Card)[];

/** What all of them have in common, as one card, and what of it is another way on some of them. */
function commonOf(cards: readonly Card[]): { card: Card; differs: ReadonlySet<string> } {
  const [first, ...others] = cards as [Card, ...Card[]];
  const differs = new Set<string>(LOOK.filter((key) => others.some((one) => !same(one[key], first[key]))));
  /** The fields of one that all of them have the same way. What the others are called is told. */
  const shared = <T extends object>(of: (card: Card) => T | undefined, name: (key: string) => string): T => {
    const all = cards.map((card) => (of(card) ?? {}) as Record<string, unknown>);
    const [mine, ...rest] = all;
    const keys = [...new Set(all.flatMap(Object.keys))];
    const isSame = (key: string) => rest.every((one) => one[key] === mine[key]);
    for (const key of keys) if (!isSame(key)) differs.add(name(key));
    return Object.fromEntries(keys.filter(isSame).map((key) => [key, mine[key]])) as T;
  };
  const colors = shared(
    (card) => card.colors,
    (role) => role,
  );
  const look = shared(
    (card) => card.look,
    (key) => `look.${key}`,
  );
  const plain = Object.fromEntries(LOOK.flatMap((key) => (differs.has(key) ? [] : [[key, first[key]]])));
  return { card: { id: "", widget: "", at: [0, 0, 1, 1], ...plain, colors, look }, differs };
}

/** What can be done with several cards, and what of their look every card has, whatever its widget is. */
export function SeveralPanel({ edit }: { edit: Editing }) {
  const { file, isLayer, picked, choose } = edit;
  const { open, menu } = useCardMenu(edit);
  const ids = picked.map(({ id }) => id).join(" ");
  const setCard = useCallback<SetCard>(
    (change, how) =>
      file.change(
        onCards(ids.split(" "), (card) => change(card) ?? card),
        { ...how, as: how?.as && `${ids} ${how.as}` },
      ),
    [file, ids],
  );
  const common = commonOf(picked);
  // A rail has no look.
  const hasRail = picked.some((card) => "rail" in card);
  const isLocked = areAll(picked, "locked");
  const isOff = areAll(picked, "off");
  const [locked, off] = [picked.filter((card) => card.locked).length, picked.filter((card) => card.off).length];
  const about = [locked > 0 && `${locked} locked`, off > 0 && `${off} hidden`].filter(Boolean).join(", ");
  return (
    <Details
      help="edit/several-at-once"
      title={nameOfAll(picked, edit)}
      about={about || "Selected together"}
      onClose={() => choose(undefined)}
    >
      <Group>
        <div className={styles.ways}>
          <Button icon="copy" tip={keysOf("duplicate")} onClick={() => duplicate(edit, picked)}>
            Duplicate
          </Button>
          <Button icon={isLocked ? "unlock" : "lock"} tip={keysOf("lock")} onClick={() => lock(edit, picked)}>
            {isLocked ? "Unlock" : "Lock"}
          </Button>
          {isLayer ? (
            <Button icon="pin" onClick={() => unpinHere(edit, picked)}>
              Unpin
            </Button>
          ) : (
            <Button onClick={(event) => open(event.currentTarget, "move")}>Move to page…</Button>
          )}
          <Button icon={isOff ? "eye" : "eye-off"} tip={keysOf("hide")} onClick={() => hide(edit, picked)}>
            {isOff ? "Show" : "Hide"}
          </Button>
          {!isLayer && <Button onClick={(event) => open(event.currentTarget, "copy")}>Copy to page…</Button>}
          <Button kind="bad" icon="trash" tip={keysOf("remove")} onClick={() => remove(edit, picked)}>
            Remove
          </Button>
        </div>
      </Group>
      <CommonConnection edit={edit} cards={picked} />
      <Dress edit={edit} widget={undefined} setCard={setCard} {...common} />
      {!hasRail && <Shape edit={edit} widget={undefined} setCard={setCard} {...common} />}
      {menu}
    </Details>
  );
}
