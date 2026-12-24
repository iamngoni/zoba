/**
 * Words in a circle
 * Text that runs around a circle, for stamps, badges and seals.
 * @for script
 * @input words: string = "FRESH EVERY MORNING • SINCE 2019 • "  What it says. End it with a sign and a space when it goes all the way round
 * @input font: string = $font-label or "Inter"  The font
 * @input weight: number = 600 [100, 900, 100]  How bold it is
 * @input size: number = 18 [6, 120]  How large it is
 * @input color: color = $ink or #16181D  Its colour
 * @input start: number = -90 [-360, 360]  Where it starts, in degrees. -90 is the top
 * @input whole: boolean = true  Spread out until it closes the circle. Otherwise it is centred on the start
 * @input inward: boolean = false  Read from the middle, for words along the lower half
 * @input tracking: number = 1 [-5, 40]  Room between letters, when it isn't spread out
 */
const { width, height, input } = zoba;
const { size } = input;
const letters = [...input.words];
if (letters.length === 0) return [];
const text = (words) => ({ type: "text", text: words, font: input.font, weight: input.weight, size, lineHeight: 1.2 });
// How far letters move on, with the pairs that stand closer together
const known = new Map();
const wide = (words) => {
  if (!known.has(words)) known.set(words, zoba.measure(text(`${words}|`)).w - zoba.measure(text("|")).w);
  return known.get(words);
};
const steps = letters.map((letter, at) => (at + 1 < letters.length ? wide(letter + letters[at + 1]) - wide(letters[at + 1]) : wide(letter)));
const radius = Math.min(width, height) / 2 - size * 1.05;
const middle = radius + (input.inward ? size * 0.75 : 0);
const total = steps.reduce((sum, step) => sum + step, 0);
const extra = input.whole ? (2 * Math.PI * middle - total) / letters.length : input.tracking;
const degrees = (long) => (long / middle) * (180 / Math.PI);
const way = input.inward ? -1 : 1;
let angle = input.start - (input.whole ? 0 : (way * degrees(total + extra * (letters.length - 1))) / 2);
return letters.map((letter, at) => {
  const own = wide(letter);
  const here = angle + way * degrees(own / 2);
  angle += way * degrees(steps[at] + extra);
  if (!letter.trim()) return null;
  const turn = (here * Math.PI) / 180;
  const box = zoba.measure(text(letter));
  // The middle of a letter's box stands above the line it is written on.
  const far = middle + way * size * 0.27;
  return {
    ...text(letter),
    fill: input.color,
    x: width / 2 + Math.cos(turn) * far - box.w / 2,
    y: height / 2 + Math.sin(turn) * far - box.h / 2,
    rotate: here + (input.inward ? -90 : 90),
  };
});
