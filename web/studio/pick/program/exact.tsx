import styles from "./program.module.css";

interface Props {
  run: string;
  with?: readonly string[];
}

/** All of what is started, as it is: the program, and each of its arguments by itself. Nothing of it is shortened. */
export const Exact = ({ run, with: given = [] }: Props) => (
  <section className={styles.exact} aria-label="What is started" data-copy>
    <code>{run}</code>
    {given.length > 0 && (
      <ol>
        {given.map((one, at) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: two can be the same, and nothing in them is kept.
          <li key={at}>{one === "" ? <em>nothing</em> : <code>{one}</code>}</li>
        ))}
      </ol>
    )}
  </section>
);
