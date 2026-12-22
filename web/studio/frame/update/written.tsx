import styles from "./update.module.css";

/** The few things that are written in a changelog: a heading, a point and a sentence. All of it is text, whoever wrote it. */
export const Written = ({ text }: { text: string }) => (
  <div className={styles.news} data-copy>
    {text.split("\n").map((line, at) => {
      const key = `${at}`;
      if (line.startsWith("## ")) return <h3 key={key}>{line.slice(3)}</h3>;
      if (line.startsWith("- "))
        return (
          <p key={key} className={styles.point}>
            {line.slice(2)}
          </p>
        );
      return line.trim() && !line.startsWith("# ") ? <p key={key}>{line}</p> : null;
    })}
  </div>
);
