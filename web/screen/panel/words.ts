// Where the words stand while the touch of a display is set up. What is touched never moves, as its place is what is measured, so the words
// take the room that it leaves: in the middle where they are clear of it, and otherwise beside it, smaller if they have to be.

/** So much stays free around what is touched, and at the edge of the display. */
const CLEAR = 8;
/** The words at their usual size first. */
const SIZES = [1, 0.9, 0.8];

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** What is free over, under and beside it. Over and under come first, as the words are in the middle there. */
function roomsBeside(mark: Box, width: number, height: number): Box[] {
  const [right, bottom] = [mark.left + mark.width, mark.top + mark.height];
  const across = { left: CLEAR, width: width - 2 * CLEAR };
  const down = { top: CLEAR, height: height - 2 * CLEAR };
  const over = { ...across, top: CLEAR, height: mark.top - 2 * CLEAR };
  const under = { ...across, top: bottom + CLEAR, height: height - bottom - 2 * CLEAR };
  const before = { ...down, left: CLEAR, width: mark.left - 2 * CLEAR };
  const after = { ...down, left: right + CLEAR, width: width - right - 2 * CLEAR };
  return [
    ...[over, under].sort((a, b) => b.height - a.height),
    ...[before, after].sort((a, b) => b.width - a.width),
  ].filter((room) => room.width > 0 && room.height > 0);
}

/** `at`: where the middle of what is touched is, in parts of the display. */
export function place(words: HTMLElement, at: [number, number] | undefined) {
  const display = words.parentElement;
  const inner = words.firstElementChild as HTMLElement | null;
  if (!display || !inner) return;
  const mark = display.querySelector<HTMLElement>(":scope > .circle, :scope > button");
  const { clientWidth: width, clientHeight: height } = display;
  const touched = mark &&
    at && {
      left: at[0] * width - mark.offsetWidth / 2,
      top: at[1] * height - mark.offsetHeight / 2,
      width: mark.offsetWidth,
      height: mark.offsetHeight,
    };
  const middle = { left: width * 0.2, top: CLEAR, width: width * 0.6, height: height - 2 * CLEAR };
  const whole = { left: CLEAR, top: CLEAR, width: width - 2 * CLEAR, height: height - 2 * CLEAR };
  const rooms = touched ? roomsBeside(touched, width, height) : [whole];

  const put = (room: Box, size: number) => {
    for (const side of ["left", "top", "width", "height"] as const) words.style[side] = `${room[side]}px`;
    words.style.setProperty("--size", String(size));
  };
  const fits = (room: Box) => inner.scrollWidth <= room.width && inner.offsetHeight <= room.height;
  const isClear = () => {
    if (!touched) return true;
    const [wide, high] = [inner.offsetWidth / 2 + CLEAR, inner.offsetHeight / 2 + CLEAR];
    const isBeside = touched.left >= width / 2 + wide || touched.left + touched.width <= width / 2 - wide;
    return isBeside || touched.top >= height / 2 + high || touched.top + touched.height <= height / 2 - high;
  };

  delete words.dataset.short;
  put(middle, 1);
  if (fits(middle) && isClear()) return;
  const isPut = () =>
    SIZES.some((size) =>
      rooms.some((room) => {
        put(room, size);
        return fits(room);
      }),
    );
  if (isPut()) return;
  // Studio says the rest in the same words.
  words.dataset.short = "";
  if (!isPut() && rooms.length > 0) put(rooms[0], SIZES[SIZES.length - 1]);
}
