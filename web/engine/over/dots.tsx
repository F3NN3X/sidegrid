import type { Page } from "../../formats/types";

/** The pages a finger goes through. One that the rail leaves out is opened by a rule, a key or a link. */
export const inTurn = (pages: Page[]) => pages.filter((page) => page.rail !== false);

/** Which of the pages is shown, for a display that is swiped. */
export function Dots({ pages, page }: { pages: Page[]; page?: string }) {
  const all = inTurn(pages);
  if (all.length < 2) return null;
  return (
    <div className="dots" aria-hidden="true">
      {all.map(({ id }) => (
        <i key={id} data-on={id === page ? "" : undefined} />
      ))}
    </div>
  );
}
