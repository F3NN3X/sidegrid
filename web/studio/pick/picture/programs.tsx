import { useEffect, useState } from "react";
import type { WireAddedFile, WirePrograms } from "../../../formats/types.ts";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { ask, whyNot } from "../../server.ts";
import { GONE } from "./mine.ts";
import styles from "./programs.module.css";

/** The icon of a program, small. */
export function Sign({ id }: { id: string }) {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    let [isOver, made] = [false, ""];
    const read = async () => {
      const answer = await ask(`/api/programs/${id}/icon`);
      if (isOver || !answer.ok) return;
      made = URL.createObjectURL(await answer.blob());
      if (isOver) URL.revokeObjectURL(made);
      else setUrl(made);
    };
    read().catch(() => {});
    return () => {
      isOver = true;
      URL.revokeObjectURL(made);
    };
  }, [id]);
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
    read().catch(() => setWhy(GONE));
    return () => {
      isOver = true;
    };
  }, []);
  const add = async (id: string) => {
    setWhy(undefined);
    try {
      const answer = await ask(`/api/programs/${id}/icon`, { method: "POST" });
      if (answer.ok) onChoose(`mine/${((await answer.json()) as WireAddedFile).name}`);
      else setWhy(answer.status === 404 ? "This program has no icon that can be read." : await whyNot(answer));
    } catch {
      setWhy(GONE);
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
      {all?.length === 0 && <p>No program is known yet. One is here once it has made a sound while Sidegrid runs.</p>}
      {all && all.length > 0 && found?.length === 0 && <p>Nothing is called this.</p>}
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
