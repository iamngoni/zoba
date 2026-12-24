/**
 * Barcode
 * The bars of a ticket, a parcel or a till slip, for any letters and numbers. It works: scanners
 * read it as Code 128.
 * @for script
 * @input words: string = "ZOBA-2026-0417"  What it says
 * @input color: color = #111111  The bars
 * @input shown: boolean = true  The words below it, too
 * @input font: string = $font-mono or "JetBrains Mono"  Their font
 * @input size: number = 12 [6, 40]  How large they are
 */
const { width, height, input } = zoba;
const WIDTHS = "212222 222122 222221 121223 121322 131222 122213 122312 132212 221213 221312 231212 112232 122132 122231 113222 123122 123221 223211 221132 221231 213212 223112 312131 311222 321122 321221 312212 322112 322211 212123 212321 232121 111323 131123 131321 112313 132113 132311 211313 231113 231311 112133 112331 132131 113123 113321 133121 313121 211331 231131 213113 213311 213131 311123 311321 331121 312113 312311 332111 314111 221411 431111 111224 111422 121124 121421 141122 141221 112214 112412 122114 122411 142112 142211 241211 221114 413111 241112 134111 111242 121142 121241 114212 124112 124211 411212 421112 421211 212141 214121 412121 111143 111341 131141 114113 114311 411113 411311 113141 114131 311141 411131 211412 211214 211232 2331112".split(" ");
const [START_B, START_C, TO_C, TO_B, STOP] = [104, 105, 99, 100, 106];
const words = [...input.words].filter((letter) => letter >= " " && letter <= "~").join("");
if (!words) return [];

// Four digits or more in a row take half the room as pairs.
const codes = [];
let inPairs = null;
for (let at = 0; at < words.length;) {
  const run = /^\d*/.exec(words.slice(at))[0].length;
  const pairs = inPairs === true ? run >= 2 : run >= 4 && run % 2 === 0;
  if (pairs !== inPairs) {
    codes.push(inPairs === null ? (pairs ? START_C : START_B) : pairs ? TO_C : TO_B);
    inPairs = pairs;
  }
  codes.push(pairs ? Number(words.slice(at, at + 2)) : words.charCodeAt(at) - 32);
  at += pairs ? 2 : 1;
}
codes.push(codes.reduce((sum, code, at) => sum + code * Math.max(1, at), 0) % 103, STOP);

const units = codes.flatMap((code) => [...WIDTHS[code]].map(Number));
const unit = width / units.reduce((sum, value) => sum + value, 0);
const layer = { type: "text", text: input.words, font: input.font, size: input.size, lineHeight: 1.25, tracking: input.size * 0.12, fill: input.color };
const label = input.shown ? zoba.measure(layer) : { w: 0, h: 0 };
const tall = height - (input.shown ? label.h + input.size * 0.4 : 0);
let x = 0;
let bars = "";
units.forEach((value, at) => {
  const wide = value * unit;
  if (at % 2 === 0) bars += `M${x.toFixed(3)} 0h${wide.toFixed(3)}v${tall.toFixed(3)}h${(-wide).toFixed(3)}Z`;
  x += wide;
});
return [
  { type: "path", name: "Bars", d: bars, fill: input.color },
  input.shown && { ...layer, x: (width - label.w) / 2, y: height - label.h },
];
