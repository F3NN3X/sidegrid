import { useState } from "react";
import type { ScreenBackground } from "../../../formats/types.ts";
import { Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { useWorn } from "../../draw/worn.ts";
import { orNone, put } from "../../files/fields.ts";
import { ColorInput, HEX } from "../../form/color.tsx";
import { Line } from "../../form/line.tsx";
import { PictureButton } from "../../pick/picture/button.tsx";
import styles from "../card/shown.module.css";
import type { Editing } from "../editing.ts";
import { type Kind, kindOf, onBack, turned, type Where } from "./changes.ts";
import { ChooseBack } from "./choose.tsx";
import { Lying, Moving, type SetBack } from "./lines.tsx";
import { useHardToRead } from "./readable.ts";

const WHERE = [
  { value: "page", title: "This page" },
  { value: "screen", title: "All pages" },
] as const;

/** Behind the cards when none is chosen: of this page, or of the whole screen. */
export function BackgroundGroup({ edit }: { edit: Editing }) {
  const { file, screen, page, id, drawn } = edit;
  const [chosen, look] = useState<Where>();
  const where = chosen ?? (page.background || !screen.background ? "page" : "screen");
  const [isChoosing, choosePicture] = useState(false);
  const { whole } = useWorn(page.theme ?? screen.theme, drawn).worn ?? {};
  const own = where === "page" ? page.background : screen.background;
  const back: ScreenBackground = own ?? {};
  const hasAll = where === "page" && screen.background !== undefined;
  // A page that has only a tint hides what is behind all pages: it is none of these then.
  const kind = hasAll && own && kindOf(own) === "theme" ? undefined : kindOf(own);
  const set: SetBack = (change, as) => file.change(onBack(where, page.id, change), { as: as && `back ${where} ${as}` });
  const hard = useHardToRead({
    name: `mine/${id}`,
    back: page.background ?? screen.background,
    cards: page.cards,
    all: screen.cards,
    whole,
  });
  /** A colour can be one of the theme's by its name. */
  const shown = (color: string | undefined) => (color && !HEX.test(color) ? whole?.palette[color] : color);
  const kinds = [
    { value: "theme", title: hasAll ? "Use shared background" : "Theme" },
    { value: "color", title: "Colour" },
    { value: "gradient", title: "Gradient" },
    { value: "picture", title: "Picture" },
  ] as const;
  const turn = (to: Kind) => {
    if (to === "picture") choosePicture(true);
    else if (to !== kind)
      file.change(turned(where, page.id, to, [whole?.palette.screen ?? "screen", whole?.palette.accent ?? "accent"]));
  };
  const { gradient, tint } = back;
  const setGradient = (more: Partial<NonNullable<typeof gradient>>, as: string) =>
    set((now) => (now.gradient ? { ...now, gradient: { ...now.gradient, ...more } } : now), as);
  const setTint = (by: number) =>
    set((now) => put(now, "tint", by > 0 ? { color: now.tint?.color ?? "accent", by } : undefined), "tint");
  return (
    <Group title="Background">
      <Line isWide label="Behind">
        <Segments options={WHERE} value={where} onValue={look} />
      </Line>
      {where === "screen" && page.background && (
        <small className={styles.none}>This page overrides the shared background.</small>
      )}
      <Line isTall label="Background type">
        <Segments options={kinds} value={kind} onValue={turn} />
      </Line>
      {kind === "color" && (
        <Line label="Colour">
          <ColorInput
            label="Colour"
            value={shown(back.color)}
            onValue={(color) => set((now) => ({ ...now, color }), "color")}
          />
        </Line>
      )}
      {kind === "gradient" && gradient && (
        <>
          <Line label="From">
            <ColorInput label="From" value={shown(gradient.from)} onValue={(from) => setGradient({ from }, "from")} />
          </Line>
          <Line label="To">
            <ColorInput label="To" value={shown(gradient.to)} onValue={(to) => setGradient({ to }, "to")} />
          </Line>
          <Line label="Direction">
            <Slider
              value={Math.round(gradient.angle ?? 180)}
              max={360}
              step={5}
              unit="°"
              onDrag={(angle) => setGradient({ angle }, "angle")}
              onValue={(angle) => setGradient({ angle }, "angle")}
            />
          </Line>
        </>
      )}
      {kind === "picture" && (
        <>
          <Line isTall label="Picture or video">
            <PictureButton
              value={back.picture}
              opens={(close) => <ChooseBack edit={edit} where={where} back={own} onClose={close} />}
            />
          </Line>
          <Lying back={back} set={set} />
          <Moving back={back} set={set} />
          <Line
            label="Base colour"
            onReset={back.color === undefined ? undefined : () => set((now) => put(now, "color", undefined))}
          >
            <ColorInput
              label="Colour under it"
              value={shown(back.color) ?? whole?.palette.screen}
              onValue={(color) => set((now) => ({ ...now, color }), "color")}
            />
          </Line>
        </>
      )}
      {/* As all pages it has their tint. One of its own would be all there is behind it. */}
      {!(hasAll && !own) && (
        <Line label="Tint" onReset={tint ? () => setTint(0) : undefined}>
          <Slider value={Math.round(tint?.by ?? 0)} unit="%" onDrag={setTint} onValue={setTint} />
        </Line>
      )}
      {tint && (
        <Line label="Tint colour">
          <ColorInput
            label="Colour of the tint"
            value={shown(tint.color)}
            onValue={(color) => set((now) => (now.tint ? { ...now, tint: { ...now.tint, color } } : now), "tint color")}
          />
        </Line>
      )}
      <SeeThrough edit={edit} least={whole?.least ?? 0} />
      {hard && (
        <Note>
          <p>{hard}</p>
        </Note>
      )}
      {isChoosing && <ChooseBack edit={edit} where={where} back={own} onClose={() => choosePicture(false)} />}
    </Group>
  );
}

/** How see-through all cards of the screen are, as far as the theme lets them. */
function SeeThrough({ edit: { file, screen }, least }: { edit: Editing; least: number }) {
  const most = 100 - least;
  const { opacity } = screen.cards ?? {};
  const set = (through: number | undefined) =>
    file.change(
      (doc) => put(doc, "cards", orNone(put(doc.cards ?? {}, "opacity", through ? 100 - through : undefined))),
      { as: "cards see-through transparency opacity" },
    );
  if (most <= 0) return <small className={styles.none}>This theme has solid cards only.</small>;
  return (
    <Line
      label="Card transparency"
      hint={least > 0 && `This theme allows up to ${most} %.`}
      onReset={opacity === undefined ? undefined : () => set(undefined)}
    >
      <Slider
        value={Math.min(most, Math.round(100 - (opacity ?? 100)))}
        max={most}
        unit="%"
        onDrag={set}
        onValue={set}
      />
    </Line>
  );
}
