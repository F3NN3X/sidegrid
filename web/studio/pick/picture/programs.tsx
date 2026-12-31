import { useEffect, useState } from "react";
import type { WireAddedFile, WirePrograms } from "../../../formats/types.ts";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { useBytes } from "../../draw/bytes.ts";
import { ask, NOT_THERE, whyNot } from "../../server.ts";
import styles from "./programs.module.css";

/** The icon of a program, small. */
export function Sign({ id }: { id: string }) {
  const url = useBytes(async (stop) => {
    const answer = await ask(`/api/programs/${id}/icon`, { signal: stop });
    return answer.ok ? answer.blob() : undefined;
  }, id)?.url;
  return url ? <img src={url} alt="" draggable={false} /> : <Icon name="image" />;
}

/** The programs the server has met. The icon of the one that is pressed goes into the library, and is a picture like any other then. */
export function Programs({ onChoose }: { onChoose: (picture: string) => void }) {
  const [all, setAll] = useState<WirePrograms["programs"]>();
  const [why, setWhy] = useState<string>();
  const [asked, ask_] = useState("");
  useEffect(() => {
    let isOver = false;
    const read = async () => {
      const answer = await ask("/api/programs");
      if (isOver) return;
      if (answer.ok) setAll(((await answer.json()) as WirePrograms).programs);
      else setWhy(await whyNot(answer));
    };
    read().catch(() => setWhy(NOT_THERE));
    return () => {
      isOver = true;
    };
  }, []);
  const add = async (id: string) => {
    setWhy(undefined);
    try {
      const answer = await ask(`/api/programs/${id}/icon`, { method: "POST" });
      if (answer.ok) onChoose(`mine/${((await answer.json()) as WireAddedFile).name}`);
      else setWhy(answer.status === 404 ? "Can't read the program icon. Choose another icon." : await whyNot(answer));
    } catch {
      setWhy(NOT_THERE);
    }
  };
  const found = all?.filter(({ title }) => title.toLowerCase().includes(asked.trim().toLowerCase()));
  return (
    <div className={styles.programs}>
      {all && all.length > 0 && (
        <Text
          type="search"
          aria-label="Search the programs"
          placeholder="Search"
          value={asked}
          onChange={({ target }) => ask_(target.value)}
        />
      )}
      {why && <p role="alert">{why}</p>}
      {all?.length === 0 && <p>Programs appear after playing audio while Sidegrid is running.</p>}
      {all && all.length > 0 && found?.length === 0 && <p>No matching programs.</p>}
      <ul aria-label="Programs">
        {found?.map(({ id, title }) => (
          <li key={id}>
            <button type="button" onClick={() => void add(id)}>
              <Sign id={id} />
              <span>{title}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
