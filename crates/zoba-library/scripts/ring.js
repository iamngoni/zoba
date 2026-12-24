/**
 * Ring
 * Parts of a whole as a ring, with a number or words in the middle. For up to six parts.
 * @for script
 * @input values: numbers = [46, 28, 17, 9]  How large the parts are
 * @input colors: string = "accent, second, ink-soft, line"  Their colours: variables of the design or #RRGGBB, with commas between them
 * @input thick: number = 26 [2, 120]  How thick the ring is
 * @input gap: number = 4 [0, 30]  How much room is between two parts
 * @input round: boolean = true  Round ends
 * @input half: boolean = false  Half a ring that opens below
 * @input title: string = "46%"  Large words in the middle
 * @input words: string = "Groceries"  Small words below them
 * @input ink: color = $ink or #16181D  The large words
 * @input soft: color = $ink-soft or #6B7280  The small words
 * @input font: string = $font-text or "Inter"  The font of the words
 */
const { width, height, input } = zoba;
const spare = ["#2F6BFF", "#F2994A", "#7C8698", "#D5D9E0", "#27AE60", "#9B51E0"];
const colors = input.colors.split(",").map((word) => word.trim().replace(/^\$/, "")).filter(Boolean);
const colorOf = (at) => {
  const word = colors[at % Math.max(colors.length, 1)];
  const known = word && zoba.value(word);
  // A name that isn't in this design isn't a colour.
  return known ?? (word && /^(#|rgb|hsl|oklch)/.test(word) ? word : spare[at % spare.length]);
};
const values = input.values.map((value) => Math.max(0, value));
const total = values.reduce((sum, value) => sum + value, 0);
if (total === 0) return [];

const { half } = input;
const radius = Math.min(width / 2, half ? height : height / 2);
const thick = Math.min(input.thick, radius);
const middle = radius - thick / 2;
const [x, y] = [width / 2, half ? height : height / 2];
const degrees = (length) => (length / middle) * (180 / Math.PI);
const whole = half ? 180 : 360;
const parts = values.filter((value) => value > 0).length;
const gap = parts > 1 ? degrees(input.gap) : 0;
const cap = input.round ? degrees(thick) / 2 : 0;
const point = (angle) => {
  const at = (angle * Math.PI) / 180;
  return [x + middle * Math.cos(at), y + middle * Math.sin(at)];
};

let from = half ? 180 : -90;
const arcs = values.map((value, at) => {
  const sweep = (value / total) * (whole + (half ? gap : 0));
  const [start, end] = [from + (half ? 0 : gap / 2), from + sweep - (half ? gap : gap / 2)];
  from += sweep;
  if (value === 0) return null;
  const fill = colorOf(at);
  // Too short for round ends: what is left of it is a dot.
  if (cap > 0 && end - start > 2 * cap && parts > 1) {
    const [first, last] = [point(start + cap), point(end - cap)];
    const isLong = end - start - 2 * cap > 180 ? 1 : 0;
    const d = `M${first}A${middle} ${middle} 0 ${isLong} 1 ${last}`;
    return { type: "path", d, stroke: { paint: fill, width: thick, align: "center", cap: "round" } };
  }
  return { type: "path", d: zoba.arc(x, y, radius - thick, radius, start, Math.max(end, start + 0.4)), fill };
});

const room = (middle - thick / 2) * 2 * 0.8;
const large = { type: "text", text: input.title, font: input.font, weight: 600, size: radius * 0.36, lineHeight: 1.1, fill: input.ink };
const small = { type: "text", text: input.words, font: input.font, size: Math.max(9, radius * 0.13), lineHeight: 1.3, fill: input.soft };
const smaller = (layer) => {
  const { w } = zoba.measure(layer);
  return w > room ? { ...layer, size: (layer.size * room) / w } : layer;
};
const lines = [large, small].filter((layer) => layer.text).map(smaller).map((layer) => ({ layer, ...zoba.measure(layer) }));
const high = lines.reduce((sum, { h }) => sum + h, 0);
let top = half ? height - high : y - high / 2;
return [
  arcs,
  lines.map(({ layer, w, h }) => {
    const placed = { ...layer, x: x - w / 2, y: top };
    top += h;
    return placed;
  }),
];
