// Newer browsers give a promise back for whatever scrolls, and TypeScript doesn't know it yet. An effect that gives one back breaks the whole
// page when it ends: with this it is an error, unless the effect has braces.
type Scrolled = Promise<void> | undefined;

interface Element {
  scrollIntoView(to?: boolean | ScrollIntoViewOptions): Scrolled;
  scroll(to?: ScrollToOptions): Scrolled;
  scroll(x: number, y: number): Scrolled;
  scrollTo(to?: ScrollToOptions): Scrolled;
  scrollTo(x: number, y: number): Scrolled;
  scrollBy(by?: ScrollToOptions): Scrolled;
  scrollBy(x: number, y: number): Scrolled;
}
