/**
 * Path of stops
 * A way that winds up the screen with a stop for each step: done, now, still to come. For lessons,
 * games, trips and onboarding.
 * @for script
 * @input count: number = 7 [2, 40]  How many stops there are
 * @input now: number = 4 [0, 40]  Which one it is at, counted from 1
 * @input color: color = $accent or #2F6BFF  Stops that are done, and the one it is at
 * @input rest: color = $line or #DADDE3  Stops still to come, and the way there
 * @input ground: color = $surface or #FFFFFF  What it stands on
 * @input size: number = 56 [16, 160]  How large a stop is, when there is room
 * @input swing: number = 0.55 [0, 1, 0.05]  How far it swings to the sides
 * @input dashed: boolean = false  The way as dots
 * @input signs: boolean = true  A check on what is done and a number on the rest
 * @input font: string = $font-display or "Inter"  The font of the numbers
 */
const { width, height, input } = zoba;
const { count, now, color, rest } = input;
const placing = (size) => (at) => {
  const reach = ((width - size * 1.4) / 2) * input.swing;
  const y = height - size * 0.7 - ((height - size * 1.4) * at) / Math.max(1, count - 1);
  return [width / 2 + Math.sin(at * 1.12) * reach, y];
};
// Smaller until none touches the next
const touch = (size) => Array.from({ length: count - 1 }, (_, at) => {
  const [[x, y], [nextX, nextY]] = [placing(size)(at), placing(size)(at + 1)];
  return Math.hypot(nextX - x, nextY - y) < size * 1.25;
}).some(Boolean);
let { size } = input;
while (size > 8 && touch(size)) size *= 0.95;
const place = placing(size);
const stops = Array.from({ length: count }, (_, at) => place(at));
const way = (from, to) => {
  const points = [];
  for (let at = from; at <= to + 1e-6; at += 0.125) points.push(place(Math.min(at, to)));
  return zoba.curve(points);
};
const line = (d, paint) => ({ type: "path", d, stroke: { paint, width: size * 0.16, align: "center", cap: "round", join: "round", ...(input.dashed ? { dash: [0.01, size * 0.34] } : {}) } });
const reached = Math.min(count, Math.max(0, now));
return [
  reached < count && line(way(Math.max(0, reached - 1), count - 1), rest),
  reached > 1 && line(way(0, reached - 1), color),
  stops.map(([x, y], at) => {
    const [isDone, isNow] = [at + 1 < reached, at + 1 === reached];
    const paint = isDone || isNow ? color : rest;
    const own = isNow ? size * 1.16 : size;
    const word = { type: "text", text: String(at + 1), font: input.font, weight: 700, size: own * 0.4, lineHeight: 1.2, fill: isNow ? zoba.inkOn(color) : zoba.mix(rest, zoba.inkOn(rest), 0.55) };
    const { w, h } = input.signs && !isDone ? zoba.measure(word) : { w: 0, h: 0 };
    return [
      isNow && { type: "ellipse", x: x - own * 0.68, y: y - own * 0.68, w: own * 1.36, h: own * 1.36, fill: zoba.fade(color, 0.2) },
      // A darker side below makes it a button to press.
      { type: "ellipse", x: x - own / 2, y: y - own / 2 + own * 0.08, w: own, h: own, fill: zoba.mix(paint, "#000000", 0.24) },
      { type: "ellipse", x: x - own / 2, y: y - own / 2, w: own, h: own, fill: paint },
      input.signs && isDone && {
        type: "path",
        d: zoba.line([[x - own * 0.17, y + own * 0.01], [x - own * 0.04, y + own * 0.14], [x + own * 0.19, y - own * 0.13]]),
        stroke: { paint: zoba.inkOn(color), width: own * 0.09, align: "center", cap: "round", join: "round" },
      },
      input.signs && !isDone && { ...word, x: x - w / 2, y: y - h / 2 },
    ];
  }),
];
