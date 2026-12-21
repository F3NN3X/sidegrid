// How everything lies, in one sheet that all stages share. The files of the elements stand beside them, and the later ones win.
import bar from "./elements/bar/bar.css?inline";
import box from "./elements/box/box.css?inline";
import divider from "./elements/divider/divider.css?inline";
import gauge from "./elements/gauge/gauge.css?inline";
import heading from "./elements/heading/heading.css?inline";
import number from "./elements/number/number.css?inline";
import stat from "./elements/stat/stat.css?inline";
import symbol from "./elements/symbol/symbol.css?inline";
import text from "./elements/text/text.css?inline";
import trend from "./elements/trend/trend.css?inline";
import engine from "./engine.css?inline";
import icon from "./icons/icon.css?inline";

const ALL = [engine, box, icon, text, heading, symbol, number, stat, divider, bar, gauge, trend];

let sheet: CSSStyleSheet | undefined;

export function engineSheet(): CSSStyleSheet {
  if (!sheet) {
    sheet = new CSSStyleSheet();
    sheet.replaceSync(ALL.join("\n"));
  }
  return sheet;
}
