// How everything lies, in one sheet that all stages share. The files of the elements stand beside them, and the later ones win.

import actions from "./actions/actions.css?inline";
import effects from "./effects/effects.css?inline";
import art from "./elements/art/art.css?inline";
import backdrop from "./elements/backdrop/backdrop.css?inline";
import bar from "./elements/bar/bar.css?inline";
import blocks from "./elements/blocks/blocks.css?inline";
import box from "./elements/box/box.css?inline";
import button from "./elements/button/button.css?inline";
import chart from "./elements/chart/chart.css?inline";
import clock from "./elements/clock/clock.css?inline";
import compass from "./elements/compass/compass.css?inline";
import divider from "./elements/divider/divider.css?inline";
import draw from "./elements/draw/draw.css?inline";
import faces from "./elements/fader/faces.css?inline";
import fader from "./elements/fader/fader.css?inline";
import gauge from "./elements/gauge/gauge.css?inline";
import heading from "./elements/heading/heading.css?inline";
import heat from "./elements/heat/heat.css?inline";
import image from "./elements/image/image.css?inline";
import lamp from "./elements/lamp/lamp.css?inline";
import list from "./elements/list/list.css?inline";
import meter from "./elements/meter/meter.css?inline";
import number from "./elements/number/number.css?inline";
import range from "./elements/range/range.css?inline";
import rings from "./elements/rings/rings.css?inline";
import share from "./elements/share/share.css?inline";
import sky from "./elements/sky/sky.css?inline";
import spectrum from "./elements/spectrum/spectrum.css?inline";
import stat from "./elements/stat/stat.css?inline";
import sunpath from "./elements/sunpath/sunpath.css?inline";
import swatch from "./elements/swatch/swatch.css?inline";
import symbol from "./elements/symbol/symbol.css?inline";
import text from "./elements/text/text.css?inline";
import timeline from "./elements/timeline/timeline.css?inline";
import toggle from "./elements/toggle/toggle.css?inline";
import trend from "./elements/trend/trend.css?inline";
import video from "./elements/video/video.css?inline";
import web from "./elements/web/web.css?inline";
import engine from "./engine.css?inline";
import icon from "./icons/icon.css?inline";
import alert from "./over/alert/alert.css?inline";
import island from "./over/island/island.css?inline";
import over from "./over/over.css?inline";
import panel from "./over/panel.css?inline";
import search from "./over/search.css?inline";
import { overRules } from "./theme/over";
import typing from "./typing/keyboard.css?inline";

const ALL = [
  engine,
  box,
  icon,
  text,
  heading,
  symbol,
  number,
  stat,
  divider,
  bar,
  range,
  gauge,
  trend,
  heat,
  meter,
  art,
  image,
  list,
  lamp,
  share,
  swatch,
  spectrum,
  button,
  fader,
  faces,
  rings,
  clock,
  compass,
  sunpath,
  blocks,
  chart,
  timeline,
  toggle,
  draw,
  web,
  video,
  backdrop,
  overRules,
  sky,
  over,
  island,
  alert,
  panel,
  typing,
  search,
  actions,
  effects,
];

let sheet: CSSStyleSheet | undefined;

export function engineSheet(): CSSStyleSheet {
  if (!sheet) {
    sheet = new CSSStyleSheet();
    sheet.replaceSync(ALL.join("\n"));
  }
  return sheet;
}
