import { type KeyboardEvent, type ReactNode, useMemo, useRef } from "react";
import type { WireMarket, WireMarketAccount } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Text } from "../../../ui/field.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { useWhen } from "../../draw/when.ts";
import { go } from "../../frame/address.ts";
import { beside } from "../../pick/beside.ts";
import { KINDS } from "../words.ts";
import styles from "./browse.module.css";
import { found, type Mine, type Sort } from "./find.ts";
import { NoneOwn } from "./none.tsx";
import { idsOf, LISTS, type Of, sortsOf } from "./own.ts";
import { Tiles } from "./tiles.tsx";

/** What is looked for, and how it is shown. It stays while the user is among what is installed. */
export interface Asked {
  typed: string;
  /** The order that was chosen for each list. Left out: its first one. */
  sorts: Partial<Record<Of, Sort>>;
  /** All there is, or one of the user's own lists while they are signed in. */
  of: Of;
}

export const EVERYTHING: Asked = { typed: "", sorts: {}, of: "all" };

interface Props {
  market: WireMarket;
  mine: Mine;
  account: WireMarketAccount | undefined;
  /** One of KINDS. Left out: all of them. */
  kind: string | undefined;
  asked: Asked;
  onAsked: (asked: Asked) => void;
  isAsking: boolean;
  /** Has Themely asked again. */
  onAgain: () => void;
  /** Begins a new sign-in. */
  onSignIn: () => void;
  chosen: string | undefined;
  onChoose: (id: string) => void;
  /** What is to be said first. */
  children?: ReactNode;
}

const NONE: readonly string[] = [];

/** What there is on Themely, as pictures, with a search over it. */
export function Browse(props: Props) {
  const when = useWhen();
  const { market, mine, account, kind, asked, onAsked, isAsking, onAgain, onSignIn, chosen, onChoose, children } =
    props;
  const box = useRef<HTMLDivElement>(null);
  const { typed } = asked;
  const isIn = account?.state === "in";
  const of = isIn ? asked.of : "all";
  const sorts = sortsOf(of);
  const sort = sorts.find(({ value }) => value === asked.sorts[of])?.value ?? sorts[0]?.value ?? "name";
  const own = of === "all" ? undefined : of;
  const ids = own && (idsOf(own, account) ?? NONE);
  const listed = useMemo(
    () =>
      market.packages.filter(
        ({ id, kinds }) => (kind === undefined || kinds.includes(kind)) && (!ids || ids.includes(id)),
      ),
    [market, kind, ids],
  );
  const all = useMemo(() => found(listed, typed, sort, mine, ids), [listed, typed, sort, mine, ids]);
  const again = (
    <Button disabled={isAsking} onClick={onAgain}>
      {isAsking ? "Asking Themely…" : "Look again"}
    </Button>
  );

  const onKeyDown = (event: KeyboardEvent) => {
    const from = event.target as HTMLElement;
    const tiles = [...(box.current?.querySelectorAll<HTMLElement>("[data-package]") ?? [])];
    const search = box.current?.querySelector<HTMLElement>("input[type=search]");
    if (from === search) {
      const [first] = all;
      if (event.key === "Enter" && first) onChoose(first.id);
      else if (event.key === "ArrowDown") tiles[0]?.focus();
      else return;
    } else {
      if (!event.key.startsWith("Arrow") || !tiles.includes(from)) return;
      const next = beside(tiles, from, event.key);
      // Up from the first ones is the search again.
      if (next) next.focus();
      else if (event.key === "ArrowUp") search?.focus();
    }
    event.preventDefault();
  };

  if (market.packages.length === 0)
    return (
      <div className={styles.browse}>
        {children}
        <Empty icon="marketplace" title={market.say ? "Nothing from Themely now" : "Themely has nothing yet"}>
          <p>{market.say ?? "Packages that others made will be here."}</p>
          <p>What is installed goes on as it is.</p>
          {again}
        </Empty>
      </div>
    );
  const none = KINDS.find(({ id }) => id === kind);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: what is in it has the focus, and the arrows go from one to the next.
    <div ref={box} className={styles.browse} onKeyDown={onKeyDown}>
      {children}
      {market.say && (
        <Note kind="alert">
          <p>{market.say}</p>
          {market.asked !== undefined && <p>{`What you see is from ${when(market.asked)}.`}</p>}
        </Note>
      )}
      {market.old && (
        <Note kind="alert">
          <p>
            This list from Themely is past its date, so nothing can be installed from it until there is a newer one.
            What is installed goes on.
          </p>
        </Note>
      )}
      <div className={styles.tools}>
        <Text
          type="search"
          aria-label="Search the Marketplace"
          placeholder="Search the Marketplace"
          value={typed}
          onChange={({ target }) => onAsked({ ...asked, typed: target.value })}
        />
        {isIn && (
          <Segments
            label="Which packages"
            options={LISTS}
            value={of}
            onValue={(next) => onAsked({ ...asked, of: next })}
          />
        )}
        <Choice
          aria-label="In which order"
          value={sort}
          options={sorts}
          onChange={({ target }) => onAsked({ ...asked, sorts: { ...asked.sorts, [of]: target.value as Sort } })}
        />
        {again}
      </div>
      {all.length > 0 ? (
        <Tiles label="Packages" all={all} mine={mine} account={account} chosen={chosen} onChoose={onChoose} />
      ) : typed.trim() && !(own && listed.length === 0) ? (
        <Empty icon="search" title="No package is about that">
          <p>
            {own
              ? "Only this list of yours is looked through."
              : "Names, authors, tags and descriptions are looked through."}
          </p>
          <Button
            onClick={() => {
              onAsked({ ...asked, typed: "", of: "all" });
              go("marketplace");
            }}
          >
            Show all
          </Button>
        </Empty>
      ) : own ? (
        <NoneOwn {...{ own, account, market, isAsking, onSignIn }} />
      ) : (
        <Empty icon={none?.icon ?? "marketplace"} title="Nothing of this kind yet">
          <Button onClick={() => go("marketplace")}>Show all</Button>
        </Empty>
      )}
    </div>
  );
}
