/**
 * Lines
 * A line chart with round numbers beside it and names below it. For how something changes
 * over time, alone or next to what it was before.
 * @for script
 * @input values: numbers = [18, 24, 21, 32, 29, 41, 38, 52]  What it shows
 * @input second: numbers = []  What to compare it with, as a dashed line
 * @input labels: string = "Jan, Feb, Mar, Apr, May, Jun, Jul, Aug"  Names below it, with commas between them
 * @input color: color = $accent or #2F6BFF  The line
 * @input ink: color = $ink-soft or #6B7280  Names and numbers
 * @input rule: color = $line or #E5E7EB  The lines across
 * @input ground: color = $surface or #FFFFFF  What it stands on
 * @input font: string = $font-text or "Inter"  The font of names and numbers
 * @input size: number = 12 [8, 24]  How large names and numbers are
 * @input before: string = ""  Stands before every number, such as $
 * @input after: string = ""  Stands after every number, such as %
 * @input thick: number = 2.5 [1, 8, 0.5]  How thick the line is
 * @input curved: boolean = true  Bends instead of corners
 * @input filled: boolean = true  Colour below the line
 * @input zero: boolean = true  The numbers start at 0
 * @input marked: boolean = true  Points out the last value
 */
const { width, height, input } = zoba;
const { values, second, color, ink, rule, ground, font, size, before, after } = input;
const all = [...values, ...second, ...(input.zero ? [0] : [])];
if (values.length === 0) return [];

const said = (value) => {
  const size = Math.abs(value);
  const digits = size.toLocaleString("en-US", size >= 10000
    ? { notation: "compact", maximumFractionDigits: 1 }
    : { maximumFractionDigits: size >= 100 ? 0 : 2 });
  return `${value < 0 ? "−" : ""}${before}${digits}${after}`;
};
const text = (words, more) => ({ type: "text", text: words, font, size, lineHeight: 1.25, fill: ink, ...more });
const wide = (words) => (words ? zoba.measure(text(words)).w : 0);

// Round numbers around everything that is shown
const [least, most] = [Math.min(...all), Math.max(...all)];
const count = Math.max(2, Math.min(6, Math.round(height / (size * 4.5))));
const [first = 0, next = first + 1] = zoba.ticks(least, most === least ? least + 1 : most, count);
const step = next - first;
const [low, high] = [Math.floor(least / step + 1e-9) * step, Math.ceil(most / step - 1e-9) * step];
const ticks = Array.from({ length: Math.round((high - low) / step) + 1 }, (_, at) => Number((low + at * step).toPrecision(12)));

// Room for the words
const names = input.labels.split(",").map((name) => name.trim());
const hasNames = names.some(Boolean);
const line = size * 1.25;
const left = Math.max(...ticks.map((tick) => wide(said(tick)))) + size;
const right = width - (input.marked ? size * 0.6 : 2);
const top = line / 2 + (input.marked ? size * 1.1 : 0);
const bottom = height - (hasNames ? line + size * 0.8 : line / 2);
const x = (at, of) => (of < 2 ? (left + right) / 2 : left + ((right - left) * at) / (of - 1));
const y = zoba.scale([low, high === low ? low + 1 : high], [bottom, top]);
const longest = Math.max(values.length, second.length);
const placed = (list) => list.map((value, at) => [x(at, longest), y(value)]);
const drawn = input.curved ? zoba.curve : zoba.line;

// Not every name when they would run into each other
const spots = names.slice(0, longest).map((name, at) => {
  const own = wide(name);
  return { name, own, at, x: Math.max(0, Math.min(width - own, x(at, longest) - own / 2)) };
});
const shown = (every) => spots.filter(({ name, at }) => name && (longest - 1 - at) % every === 0);
const touch = (list) => list.some((spot, at) => at > 0 && spot.x < list[at - 1].x + list[at - 1].own + size * 0.8);
let every = 1;
while (every < longest && touch(shown(every))) every += 1;
const points = placed(values);
const [lastX, lastY] = points[points.length - 1];
const last = said(values[values.length - 1]);

return [
  ticks.map((tick) => [
    { type: "rect", x: left, y: Math.round(y(tick)), w: width - left, h: 1, fill: tick === 0 && low < 0 ? ink : rule },
    text(said(tick), { x: 0, y: y(tick) - line / 2, w: left - size, textAlign: "right" }),
  ]),
  shown(every).map((spot) => text(spot.name, { x: spot.x, y: height - line })),
  input.filled && {
    type: "path",
    d: zoba.area(points, y(Math.max(low, Math.min(0, high))), input.curved),
    fill: { paint: "linear", from: [0, 0], to: [0, 1], stops: [[zoba.fade(color, 0.26), 0], [zoba.fade(color, 0), 1]] },
  },
  second.length > 1 && {
    type: "path",
    d: drawn(placed(second)),
    stroke: { paint: ink, width: Math.max(1, input.thick * 0.6), align: "center", dash: [2, 5], cap: "round", join: "round" },
    opacity: 0.8,
  },
  points.length > 1 && {
    type: "path",
    d: drawn(points),
    stroke: { paint: color, width: input.thick, align: "center", cap: "round", join: "round" },
  },
  input.marked && {
    type: "ellipse",
    x: lastX - size * 0.5,
    y: lastY - size * 0.5,
    w: size,
    h: size,
    fill: color,
    stroke: { paint: ground, width: size * 0.2, align: "outside" },
  },
  input.marked && text(last, { x: Math.max(left, lastX - wide(last) * 1.08 + size * 0.5), y: Math.max(0, lastY - line - size * 0.8), weight: 600, fill: color }),
];
