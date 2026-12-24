/**
 * Stars
 * A night sky: many small stars, a few bright ones, and some that are joined to a figure. For dark
 * covers and empty places.
 * @for script
 * @input color: color = #FFFFFF  The stars
 * @input count: number = 220 [1, 1500]  How many there are
 * @input size: number = 1.6 [0.4, 8, 0.1]  How large most of them are
 * @input figures: number = 2 [0, 8]  How many figures there are
 * @input line: color = #FFFFFF40  The lines of the figures
 * @input band: boolean = true  Most of them lie along a band, like the Milky Way
 * @input place: number = 0 [0, 100]  Another part of the sky
 */
const { width, height, input } = zoba;
for (let at = 0; at < input.place * 3; at += 1) Math.random();
const tilt = 0.5 + Math.random() * 0.4;
const middle = (x) => height * (0.85 - (x / width) * tilt);
const spot = () => {
  const [x, y] = [Math.random() * width, Math.random() * height];
  if (!input.band || Math.random() < 0.45) return [x, y];
  // Three together lie close to the middle more often.
  const off = (Math.random() + Math.random() + Math.random() - 1.5) * height * 0.32;
  return [x, middle(x) + off];
};
const at = (value) => Math.round(value * 100) / 100;
const disc = (x, y, radius) => `M${at(x - radius)} ${at(y)}a${at(radius)} ${at(radius)} 0 1 0 ${at(radius * 2)} 0a${at(radius)} ${at(radius)} 0 1 0 ${at(-radius * 2)} 0Z`;
// Three layers for all of them: faint, clear and bright
const tones = ["", "", ""];
for (let star = 0; star < input.count; star += 1) {
  const [x, y] = spot();
  const kind = Math.random();
  const tone = kind < 0.55 ? 0 : kind < 0.93 ? 1 : 2;
  tones[tone] += disc(x, y, (input.size / 2) * [0.7, 1, 1.9][tone] * (0.7 + Math.random() * 0.6));
}
const figures = Array.from({ length: input.figures }, (_, one) => {
  const reach = Math.min(width, height) * 0.2;
  let [x, y] = [width * ((one + 0.3 + Math.random() * 0.4) / input.figures), height * (0.2 + Math.random() * 0.5)];
  let angle = Math.random() * 2 * Math.PI;
  const points = Array.from({ length: 5 + Math.floor(Math.random() * 3) }, () => {
    const point = [x, y];
    angle += (Math.random() - 0.5) * 2;
    const step = reach * (0.35 + Math.random() * 0.4);
    [x, y] = [Math.min(width * 0.96, Math.max(width * 0.04, x + Math.cos(angle) * step)), Math.min(height * 0.92, Math.max(height * 0.08, y + Math.sin(angle) * step))];
    return point;
  });
  return [
    { type: "path", d: zoba.line(points), stroke: { paint: input.line, width: 1, align: "center" } },
    { type: "path", d: points.map(([px, py], n) => disc(px, py, input.size * (n % 3 === 0 ? 1.7 : 1.2))).join(""), fill: input.color },
  ];
});
return [{
  type: "frame",
  w: width,
  h: height,
  clip: true,
  children: [...tones.map((d, tone) => d && { type: "path", d, fill: zoba.fade(input.color, [0.45, 0.8, 1][tone]) }), ...figures.flat()].filter(Boolean),
}];
