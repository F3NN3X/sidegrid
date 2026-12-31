import { useEffect, useMemo, useRef, useState } from "react";
import type { WireMarketPackage, WirePackage } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Entry, Head } from "../../ui/list.tsx";
import { Note } from "../../ui/note.tsx";
import { go, replace } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { InstallDialog } from "../frame/open/install.tsx";
import { UseScreen } from "../frame/open/use-screen.tsx";
import { lookAgain, useUpdates } from "../frame/package-updates.ts";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ask } from "../server.ts";
import { AccountButton, AccountDialog } from "./account/account.tsx";
import { canGet } from "./account/standing.ts";
import { useAccount } from "./account/use-account.ts";
import { type Asked, Browse, EVERYTHING } from "./browse/browse.tsx";
import { PackageDetails } from "./browse/details.tsx";
import { idsOf } from "./browse/own.ts";
import { Installed } from "./installed/installed.tsx";
import { InstalledDetails } from "./installed/package.tsx";
import { useHandling } from "./installed/use-handling.ts";
import { useShown } from "./installed/use-shown.ts";
import { useMarket } from "./market.ts";
import { usePackages } from "./packages.ts";
import { TryIt } from "./try/try.tsx";
import { KINDS } from "./words.ts";
import { Yours } from "./yours/yours.tsx";

const INSTALLED = "installed";
const TRY = "try";
const YOURS = "yours";
/** What Themely said of the account is new enough for so long. */
const JUST = 60_000;

/**
 * What others made: what there is on Themely, and what is installed here. The address says what is shown: `#marketplace`, one of its kinds
 * as `#marketplace/themes`, `#marketplace/installed`, or `#marketplace/yours` for what the user sent there. With a package behind it, `#marketplace/acme.box` leads to where that can be got,
 * and `#marketplace/installed/acme.box` to the one that is here. At `#marketplace/try/acme.box` it is tried.
 */
export default function Marketplace({ rest: [asked, one] }: SectionProps) {
  const here = usePackages();
  const { now: market, isKept, isAsking, look } = useMarket();
  const account = useAccount();
  /** The account is open. With one in it, because that is to be bought. */
  const [signing, setSigning] = useState<{ wanted?: WireMarketPackage }>();
  // Themely was asked since, by itself or with "Look now": what can be got is another list then.
  const heard = useUpdates()?.asked ?? 0;
  const isBehind = market !== undefined && heard > (market.asked ?? 0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each time it was heard.
  useEffect(() => {
    if (isBehind) void look();
  }, [isBehind, heard, look]);
  const [filter, setFilter] = useState<Asked>(EVERYTHING);
  const [chosen, choose] = useState<string>();
  /** The one that is being installed. */
  const [got, setGot] = useState<{ one: WireMarketPackage; isUpdate: boolean; tried?: string }>();
  /** The one whose screens are looked at. */
  const [shown, setShown] = useState<WirePackage>();
  const { packages } = here;
  const mine = useMemo(() => new Map(packages?.map((own) => [own.id, own])), [packages]);

  const isInstalled = asked === INSTALLED;
  const isYours = asked === YOURS;
  // Back from there nothing is chosen: the details would take the focus from who comes with the keys.
  if ((isInstalled || isYours) && chosen !== undefined) choose(undefined);
  const kind = KINDS.find(({ id }) => id === asked)?.id;
  /** One that somebody was sent here for. */
  const brought = asked?.includes(".") ? asked : undefined;
  const isKnown = market !== undefined && packages !== undefined;
  const isOnThemely = market?.packages.some(({ id }) => id === brought);
  const isHere = brought !== undefined && mine.has(brought) && mine.get(brought)?.state !== "missing";
  /** The one that is open for that. The address says it until Themely has: it can have been withdrawn since. */
  const led = useRef<string>(undefined);
  useEffect(() => {
    if (brought === undefined) led.current = undefined;
    if (brought === undefined || !isKnown) return;
    if (isOnThemely) {
      if (led.current !== brought) {
        setFilter((before) => ({ ...before, typed: "", of: "all" }));
        choose(brought);
      }
      led.current = brought;
      if (!isKept) replace("marketplace");
    } else if (isHere && !isKept) replace("marketplace", INSTALLED, brought);
  }, [brought, isKnown, isKept, isOnThemely, isHere]);

  const triedId = asked === TRY ? one : undefined;
  const tried = market?.packages.find(({ id, tries }) => id === triedId && tries);
  const isTriedHere = triedId !== undefined && mine.has(triedId) && mine.get(triedId)?.state !== "missing";
  // Once it is installed it isn't tried any more, and one that can't be tried never is.
  const isOver = triedId !== undefined && isKnown && !got && (isTriedHere || (!tried && !isKept));
  useEffect(() => {
    if (isOver) replace("marketplace", triedId);
  }, [isOver, triedId]);

  const listed = isInstalled || isYours ? undefined : market?.packages.find(({ id }) => id === chosen);
  const isThere = listed !== undefined;
  // It can be far down.
  useEffect(() => {
    if (!isThere || chosen === undefined) return;
    const tile = document.querySelector(`main [data-package="${CSS.escape(chosen)}"]`);
    tile?.scrollIntoView({ block: "nearest" });
  }, [chosen, isThere]);

  /** The one that was got last. The button for that goes with what it did, and whoever pressed it goes on from the package. */
  const [from, setFrom] = useState<string>();
  const now = from === undefined ? undefined : mine.get(from);
  // biome-ignore lint/correctness/useExhaustiveDependencies: when the question is gone, and when the package is another one.
  useEffect(() => {
    if (got || from === undefined || !document.activeElement?.matches("body, main")) return;
    const name = CSS.escape(from);
    const head = document.querySelector("aside:not([hidden]) > header[data-help]");
    const other = document.querySelector<HTMLElement>(`main :is([data-package="${name}"], [data-remove="${name}"])`);
    (head?.parentElement ?? other)?.focus();
  }, [got, from, now?.version, now?.state]);

  /** `tried`: the version that was tried. */
  const get = (one: WireMarketPackage, tried?: string) => {
    setFrom(one.id);
    const own = mine.get(one.id);
    setGot({ one, isUpdate: own !== undefined && own.state !== "missing", tried });
  };
  const after = () => {
    void lookAgain();
    void here.look();
    void look();
    // What was tried can have told that the sign-in is over, or that something was paid back.
    void account.look();
  };

  const shownAs = useShown();
  const sentFor = isInstalled ? one : undefined;
  const handling = useHandling({
    look: here.look,
    market,
    account: account.now,
    shown: shownAs,
    onGet: get,
    onScreens: setShown,
  });
  /** The one among what is installed that the details are about. With all there is of each in the middle there are none. */
  const opened = sentFor === undefined || shownAs.view === "details" ? undefined : mine.get(sentFor);

  const entry = (title: string, icon: Parameters<typeof Entry>[0]["icon"], count: number | undefined, to?: string) => (
    <Entry
      key={title}
      {...{ title, icon, count }}
      on={to === INSTALLED ? isInstalled : to === YOURS ? isYours : !isInstalled && !isYours && kind === to}
      onChoose={() => (to === undefined ? go("marketplace") : go("marketplace", to))}
    />
  );
  const countOf = (id: string) => market?.packages.filter(({ kinds }) => kinds.includes(id)).length;
  const list = (
    <>
      {entry("Everything", "marketplace", market?.packages.length)}
      {KINDS.map(({ id, title, icon }) => entry(title, icon, countOf(id), id))}
      <Head>On this PC</Head>
      {entry("Installed", "check", packages?.length, INSTALLED)}
      {entry("Yours", "upload", undefined, YOURS)}
    </>
  );

  const onAsked = (next: Asked) => {
    // It can have become another one on Themely since.
    const { now, isBusy } = account;
    if (next.of !== filter.of && next.of !== "all" && !isBusy) {
      // The library can still have been on its way when the account was told.
      const isKnown = idsOf(next.of, now) !== undefined || now?.noLibrary;
      if (!isKnown || Date.now() - (now?.asked ?? 0) > JUST) void account.look(true);
    }
    setFilter(next);
  };

  const body = () => {
    if (isYours) return <Yours />;
    if (isInstalled)
      return packages ? (
        <Installed here={{ ...here, packages }} handling={handling} shown={shownAs} asked={one} />
      ) : (
        <Waiting />
      );
    // One that isn't among what was heard last can still come, and where it leads is only known then.
    if (!market || !packages || (isKept && brought !== undefined && !isOnThemely)) return <Waiting />;
    return (
      <Browse
        {...{ market, mine, kind, chosen, onAsked }}
        isAsking={isAsking || (filter.of !== "all" && account.isBusy)}
        account={account.now}
        asked={filter}
        onAgain={() => {
          void look(true);
          if (account.now?.state === "in") void account.look(true);
        }}
        onSignIn={() => {
          setSigning({});
          void account.signIn();
        }}
        onChoose={choose}
      >
        {brought !== undefined && !isOnThemely && !isHere && (
          <Note>
            <p>
              {market.say
                ? `Couldn't check Themely for ${brought}. Try again.`
                : `No active release of ${brought} on Themely.`}{" "}
              When you have its file, install that: everything you made with it then works again, with its settings.
            </p>
            <Button onClick={() => go("marketplace", INSTALLED)}>Install from a file</Button>
          </Note>
        )}
      </Browse>
    );
  };

  const details = () => {
    if (opened)
      return (
        <InstalledDetails
          {...handling.wholeOf(handling.itemOf(opened))}
          onClose={() => replace("marketplace", INSTALLED)}
        />
      );
    if (!listed || !market) return undefined;
    return (
      <PackageDetails
        one={listed}
        {...{ market, mine, account }}
        onGet={get}
        onTry={({ id }) => go("marketplace", TRY, id)}
        onSignIn={() => setSigning({ wanted: listed })}
        onScreens={setShown}
        onClose={() => choose(undefined)}
      />
    );
  };

  const shop = () => (
    <>
      <Top title="Marketplace" about={isInstalled ? "Installed" : isYours ? "Yours" : "Browse"}>
        <AccountButton account={account} onOpen={() => setSigning({})} />
      </Top>
      <Layout list={list} details={details()} detailsOf={opened ? `${INSTALLED} ${opened.id}` : listed?.id}>
        {body()}
      </Layout>
    </>
  );

  return (
    <>
      {asked !== TRY && shop()}
      {asked === TRY && !(tried && packages && !isOver) && (
        <>
          <Top title="Marketplace" />
          <Layout>
            <Waiting />
          </Layout>
        </>
      )}
      {tried && packages && !isOver && (
        <TryIt
          key={tried.id}
          one={tried}
          onKeep={(version) => get(tried, version)}
          onBack={() => (chosen === tried.id ? go("marketplace") : go("marketplace", tried.id))}
        />
      )}
      {signing && (
        <AccountDialog
          account={account}
          wanted={signing.wanted}
          packages={market?.packages ?? []}
          onGet={signing.wanted && market && canGet(signing.wanted, market, account.now) ? get : undefined}
          onShow={(id) => {
            setSigning(undefined);
            go("marketplace", id);
          }}
          onClose={() => setSigning(undefined)}
        />
      )}
      {got && (
        <InstallDialog
          help="packages/install-one"
          title={`${got.one.title} from Themely`}
          of={got.one.id}
          get={() => ask(`/api/market/${got.one.id}/offer`, { method: "POST" })}
          after={after}
          isUpdate={got.isUpdate}
          tried={got.tried}
          onClose={() => setGot(undefined)}
        />
      )}
      {shown && (
        <Dialog
          title={`Screens of ${shown.title}`}
          onClose={() => setShown(undefined)}
          foot={<Button onClick={() => setShown(undefined)}>Close</Button>}
        >
          {shown.inside?.screens.map(({ id }) => (
            <UseScreen key={id} name={`${shown.id}/${id}`} onDone={() => setShown(undefined)} />
          ))}
        </Dialog>
      )}
    </>
  );
}
