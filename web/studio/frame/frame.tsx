import { Component, type ComponentType, type ReactNode, useEffect, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { Tips } from "../../ui/tip.tsx";
import { isEditor } from "../editor.ts";
import { files } from "../files/use.ts";
import { useHelpKeys } from "../help/open.ts";
import { HelpPanel } from "../help/panel.tsx";
import { begin, useAddress } from "./address.ts";
import { openSettings } from "./app.ts";
import { useClosing } from "./closing.ts";
import { Dock } from "./dock.tsx";
import { FailedBackup } from "./failed-backup.tsx";
import { useFirstStart } from "./first-start.ts";
import { useFocusKept } from "./focus.ts";
import styles from "./frame.module.css";
import { isKey } from "./keys/list.ts";
import { LaterFiles } from "./later-files.tsx";
import { Layout, TellListed } from "./layout.tsx";
import { useLook } from "./look.ts";
import { Messages } from "./messages.tsx";
import { OnlyHere } from "./only-here.tsx";
import { Files } from "./open/files.tsx";
import { useParts } from "./parts.ts";
import { Finder } from "./search/finder.tsx";
import { isShut, SECTIONS, type Section, type SectionProps } from "./sections.ts";
import { ServerNotes } from "./server-notes.tsx";
import { Top, TopLine, TopPlace } from "./top.tsx";
import { LeaveQuestion } from "./unsaved.tsx";
import { UpdateCard } from "./update/card.tsx";

/** A section whose page is here, or why it isn't. */
interface Opened {
  section: Section;
  Page?: ComponentType<SectionProps>;
}

/** Fetches the page of a section. The one before it stays until then, so nothing is empty in between. */
function useOpened(section: Section): [Opened | undefined, () => void] {
  const [opened, setOpened] = useState<Opened>();
  const [times, setTimes] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another time is another try.
  useEffect(() => {
    let isOver = false;
    if (isShut(section.id)) return setOpened({ section, Page: OnlyHere });
    section.load().then(
      ({ default: Page }) => isOver || setOpened({ section, Page }),
      () => isOver || setOpened({ section }),
    );
    return () => {
      isOver = true;
    };
  }, [section, times]);
  return [opened, () => setTimes(times + 1)];
}

/** Keeps a fault in one section to that section: the dock and the others go on. */
class Kept extends Component<{ children: ReactNode; instead: (again: () => void) => ReactNode }, { broke: boolean }> {
  state = { broke: false };
  static getDerivedStateFromError = () => ({ broke: true });
  render() {
    return this.state.broke ? this.props.instead(() => this.setState({ broke: false })) : this.props.children;
  }
}

function Broken({ section, again }: { section: Section; again: () => void }) {
  return (
    <>
      <Top title={section.title} />
      <Layout>
        <Empty icon="alert" title={`${section.title} can't be shown`}>
          <p>Displays are still running. Try again or restart Sidegrid.</p>
          <Button onClick={again}>Try again</Button>
        </Empty>
      </Layout>
    </>
  );
}

const save = () => files.lastSave();

/** As in many programs, wherever the keys are. */
function useSettingsKey() {
  useEffect(() => {
    const hear = (event: KeyboardEvent) => {
      if (event.repeat || !isKey(event, "settings")) return;
      event.preventDefault();
      openSettings();
    };
    window.addEventListener("keydown", hear);
    return () => window.removeEventListener("keydown", hear);
  }, []);
}

/** The studio's window: the dock and the top line, and the section that the address names. */
export function Frame() {
  useLook();
  useFocusKept();
  useClosing(save);
  useSettingsKey();
  useParts();
  useHelpKeys();
  useFirstStart(SECTIONS[0].id);
  const { section: name, rest } = useAddress();
  const here = SECTIONS.find((section) => section.id === name) ?? SECTIONS[0];
  useEffect(() => {
    if (name !== here.id) begin(here.id);
  }, [name, here]);
  const [opened, again] = useOpened(here);
  /** What the address says is for the section it names. While that one is on its way, the one before it stays where it was. */
  const [stays, setStays] = useState(rest);
  if (opened?.section === here && stays !== rest) setStays(rest);
  const [place, setPlace] = useState<HTMLElement | null>(null);
  const [listed, setListed] = useState(false);
  const Page = opened?.Page;
  return (
    <TopPlace value={place}>
      <TellListed value={setListed}>
        <div className={styles.frame}>
          <TopLine place={setPlace} />
          <div className={styles.desk}>
            <div className={styles.work}>
              {(isEditor || !(opened?.section ?? here).isAlone) && <Dock here={here.id} joined={listed} />}
              {opened && (
                <Kept key={opened.section.id} instead={(retry) => <Broken section={opened.section} again={retry} />}>
                  {Page ? (
                    <Page rest={opened.section === here ? rest : stays} />
                  ) : (
                    <Broken section={opened.section} again={again} />
                  )}
                </Kept>
              )}
            </div>
            <HelpPanel />
          </div>
          <Files />
          <Finder section={here.id} />
          {!isEditor && <UpdateCard instead={<FailedBackup instead={<ServerNotes />} />} />}
          {!isEditor && <LaterFiles />}
          <Messages />
          <LeaveQuestion />
          <Tips />
        </div>
      </TellListed>
    </TopPlace>
  );
}
