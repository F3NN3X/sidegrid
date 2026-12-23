import type { Page, RailPages } from "../../../../formats/types.ts";
import { Switch } from "../../../../ui/switch.tsx";
import { Line } from "../../../form/line.tsx";
import { Ordered } from "../../../form/ordered.tsx";
import { ConditionChooser } from "../../../pick/condition/condition.tsx";
import type { Editing } from "../../editing.ts";
import { railPage } from "../../pages/changes.ts";
import { markPage } from "./changes.ts";
import { Look, type SetOne } from "./look.tsx";
import styles from "./rail.module.css";

const has = ({ rail, badge }: Page) =>
  rail === false ? "Not on the rail" : badge === undefined ? undefined : "Has a mark";

/** The keys of all pages: how they look, and of each whether it is there and when it has a mark. */
export function PagesFields(props: { edit: Editing; item: RailPages; setOne: SetOne<RailPages> }) {
  const { edit, item, setOne } = props;
  const { file, screen } = edit;
  return (
    <>
      <small className={styles.about}>
        Each page has a key here, in the order over the page. A new one gets its own by itself.
      </small>
      <Look item={item} setOne={setOne} />
      <Ordered
        label="Pages"
        items={screen.pages}
        nameOf={(page) => (page as Page).id}
        say={(page) => ({ title: (page as Page).title, about: has(page as Page) })}
        inside={(one) => {
          const { id, title, rail, badge } = one as Page;
          return (
            <>
              <Line label="On the rail">
                <Switch checked={rail !== false} onChange={({ target }) => file.change(railPage(id, target.checked))} />
              </Line>
              {rail !== false && (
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
            </>
          );
        }}
      />
    </>
  );
}
