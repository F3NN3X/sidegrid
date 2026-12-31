import type { ReactNode } from "react";
import { Icon } from "../../../ui/icon.tsx";
import { MINE } from "../../files/names.ts";
import { Opener } from "../opener.tsx";
import type { OfTheme } from "./dialog.tsx";
import { fontBy, useFonts } from "./mine.ts";
import { lettersOf, Sample } from "./sample.tsx";

interface Props {
  value: string | undefined;
  ofTheme?: OfTheme[];
  none: string;
  opens: (close: () => void) => ReactNode;
}

/** A button with the font that is chosen on it, in its own letters. It opens what chooses another. */
export function FontButton({ value, ofTheme, none, opens }: Props) {
  // Which there are is read again for each that is chosen: it can have come just now.
  const { fonts } = useFonts(value);
  const id = value?.startsWith(MINE) ? value.slice(MINE.length) : undefined;
  const own = id === undefined ? undefined : fontBy(fonts, id);
  const isLost = id !== undefined && fonts !== undefined && !own;
  const title = own?.title ?? ofTheme?.find((one) => one.id === value)?.title ?? id ?? value;
  return (
    <Opener popup="dialog" sign={<Icon name={isLost ? "alert" : "font"} />} opens={(_, close) => opens(close)}>
      {value === undefined ? (
        none
      ) : (
        <Sample of={own && lettersOf(own.id)}>{isLost ? `${title} is gone` : title}</Sample>
      )}
    </Opener>
  );
}
