import type { ReactNode } from "react";
import type { IconName } from "../../ui/icon.tsx";
import { Entry } from "../../ui/list.tsx";
import { Empty } from "../../ui/note.tsx";
import { go } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import styles from "./tabs.module.css";

/** What Rules has, in the order of its list. */
const TABS = [
  { id: "pages", title: "Pages", icon: "screens" },
  { id: "alerts", title: "Alerts", icon: "alert" },
  { id: "scenes", title: "Scenes", icon: "list" },
  { id: "island", title: "Island", icon: "dock" },
  { id: "history", title: "History", icon: "clock" },
] as const satisfies readonly { id: string; title: string; icon: IconName }[];

/** The top of the list: which part of Rules is open. `count`: how many of that part want to be seen. */
export function Tabs({ on, count }: { on: (typeof TABS)[number]["id"]; count?: number }) {
  return (
    <div className={styles.tabs}>
      {TABS.map(({ id, title, icon }) => (
        <Entry
          key={id}
          {...{ title, icon }}
          on={id === on}
          count={id === on ? count : undefined}
          onChoose={() => go("rules", id)}
        />
      ))}
    </div>
  );
}

/** What stands there instead of the rules of a screen, with a title. Without one they are on their way. */
export function Instead({ on, title, children }: { on: "pages" | "island"; title?: string; children?: ReactNode }) {
  return (
    <>
      <Top title="Rules" />
      <Layout list={<Tabs on={on} />}>
        {title ? (
          <Empty icon={on === "pages" ? "rules" : "dock"} title={title}>
            {children}
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}
