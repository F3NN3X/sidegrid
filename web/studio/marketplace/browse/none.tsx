import type { WireMarket, WireMarketAccount } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import type { IconName } from "../../../ui/icon.tsx";
import { Empty } from "../../../ui/note.tsx";
import { go } from "../../frame/address.ts";
import { idsOf, type Own } from "./own.ts";

const WORDS: Record<Own, { icon: IconName; are: string; none: string; how: string; gone: string }> = {
  favorites: {
    icon: "heart",
    are: "your favourites",
    none: "No favourites yet",
    how: "Press the heart of a package on its page on Themely, and it is here the next time you look.",
    gone: "None of your favourites is on Themely now",
  },
  downloads: {
    icon: "download",
    are: "your downloads",
    none: "No downloads yet",
    how: "Includes packages installed while signed in and downloads from Themely.",
    gone: "Nothing you downloaded is on Themely now",
  },
  bought: {
    icon: "marketplace",
    are: "your purchases",
    none: "No purchases yet",
    how: "Buy packages on Themely in your browser. Purchases appear here.",
    gone: "Nothing you bought is on Themely now",
  },
};

interface Props {
  own: Own;
  account: WireMarketAccount | undefined;
  market: WireMarket;
  isAsking: boolean;
  /** Begins a new sign-in. */
  onSignIn: () => void;
}

/** Why there is nothing to see in one of the user's own lists, and what helps. */
export function NoneOwn({ own, account, market, isAsking, onSignIn }: Props) {
  const { icon, are, none, how, gone } = WORDS[own];
  const ids = idsOf(own, account);
  if (own !== "bought" && account?.noLibrary)
    return (
      <Empty icon={icon} title={`Sign in again to see ${are}`}>
        <p>
          You are signed in, but from before Sidegrid could ask Themely for them. After this one time they are here.
        </p>
        <Button kind="main" onClick={onSignIn}>
          Sign in again
        </Button>
      </Empty>
    );
  if (!ids)
    return isAsking ? (
      <Empty icon={icon} title="Asking Themely…" />
    ) : (
      <Empty icon="alert" title={`Can't load ${are} from Themely`}>
        <p>Try again later. Installed packages still work.</p>
      </Empty>
    );
  if (ids.length === 0)
    return (
      <Empty icon={icon} title={none}>
        <p>{how}</p>
      </Empty>
    );
  if (!market.packages.some(({ id }) => ids.includes(id)))
    return (
      <Empty icon={icon} title={gone}>
        <p>What was withdrawn, or isn't public any more, isn't shown. What is installed goes on as it is.</p>
      </Empty>
    );
  return (
    <Empty icon={icon} title={`Nothing of this kind among ${are}`}>
      <Button onClick={() => go("marketplace")}>Show all types</Button>
    </Empty>
  );
}
