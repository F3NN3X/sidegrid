// Which device a site is told that it is on, in Sidegrid's own browser. A page in a card's frame can't be told that.
import { Choice } from "../../../ui/choice.tsx";
import { Draft } from "../../form/draft.tsx";
import { Line } from "../../form/line.tsx";

const PC = "pc";
const OWN = "own";
const DEVICES = [
  { value: PC, title: "This PC" },
  { value: "iphone", title: "iPhone" },
  { value: "android", title: "Android phone" },
  { value: "ipad", title: "iPad" },
  { value: "android-tablet", title: "Android tablet" },
  { value: "tv", title: "TV" },
  { value: OWN, title: "Your own text" },
];
/** As long as it can be, and only letters that go into a request (crates/sidegrid-server/src/http/sites.rs). */
const LONGEST = 300;
const wrong = (text: string) =>
  text.length > LONGEST
    ? `Use up to ${LONGEST} characters.`
    : /[^ -~]/.test(text)
      ? "Use only letters, digits and signs without accents."
      : undefined;

export interface Seen {
  sees?: string;
  agent?: string;
}
/** What the app is told of it, as the server tells it for the card. */
export const clientOf = ({ sees, agent }: Seen): Seen => {
  if (sees === OWN) return { agent: agent?.trim() };
  // One that isn't known, from a file changed by hand, is this PC, as on the card.
  return sees !== PC && DEVICES.some(({ value }) => value === sees) ? { sees } : {};
};

export function Sees({ sees = PC, agent = "", set }: Seen & { set: (what: "sees" | "agent", to?: string) => void }) {
  return (
    <>
      <Line
        label="Site sees"
        hint="Phones often get a layout for narrow cards. Some sites still turn you away."
        onReset={sees === PC ? undefined : () => set("sees")}
      >
        <Choice
          value={sees}
          options={DEVICES}
          onChange={({ target }) => set("sees", target.value === PC ? undefined : target.value)}
        />
      </Line>
      {sees === OWN && (
        <Line label="Browser name" hint="The user agent the site gets. Empty: this PC's.">
          <Draft value={agent} wrong={wrong} onValue={(to) => set("agent", to || undefined)} />
        </Line>
      )}
    </>
  );
}
