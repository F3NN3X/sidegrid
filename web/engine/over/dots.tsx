import type { Page } from "../../formats/types";

/** Which of the pages is shown, for a display that is swiped. */
export function Dots({ pages, page }: { pages: Page[]; page?: string }) {
  if (pages.length < 2) return null;
  return (
    <div className="dots" aria-hidden="true">
      {pages.map(({ id }) => (
        <i key={id} data-on={id === page ? "" : undefined} />
      ))}
    </div>
  );
}
