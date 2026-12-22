import { Icon } from "../../../ui/icon.tsx";
import { pictureInWords } from "../../form/words.ts";
import { Opener } from "../opener.tsx";
import { useNameOf } from "../value/now.ts";
import { smallOf, useSmall } from "./mine.ts";
import styles from "./picture.module.css";

function Sign({ picture }: { picture: string }) {
  const isVideo = /\.(mp4|webm)$/i.test(picture);
  const url = useSmall(picture.startsWith("mine/") && !isVideo ? smallOf(picture.slice("mine/".length)) : undefined);
  return url ? (
    <img className={styles.sign} src={url} alt="" draggable={false} />
  ) : (
    <Icon name={isVideo ? "film" : "image"} />
  );
}

interface Props {
  value: string | undefined;
  none?: string;
  opens: (close: () => void) => React.ReactNode;
}

/** A button with the picture that is chosen on it. It opens what chooses another. */
export function PictureButton({ value, none = "Choose a picture", opens }: Props) {
  const nameOf = useNameOf();
  return (
    <Opener popup="dialog" sign={value && <Sign picture={value} />} opens={(_, close) => opens(close)}>
      {value ? pictureInWords(value, nameOf) : none}
    </Opener>
  );
}
