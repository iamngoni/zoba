/**
 * Dots
 * An even net of dots that grow and shrink like a wave. For grounds and corners.
 * @for script
 * @input color: color = $accent or #2F6BFF  The dots
 * @input gap: number = 16 [5, 80]  How far apart they are
 * @input least: number = 0.08 [0, 1, 0.01]  How large the smallest is, 1 being as wide as the gap
 * @input most: number = 0.7 [0, 1.4, 0.01]  How large the largest is
 * @input shape: enum("wave", "middle", "corner", "below", "hills") = "wave"  Where they are large
 * @input size: number = 260 [40, 1600]  How long a wave is, or how large the hills are
 * @input turned: boolean = false  Every other row stands between the dots of the one before
 * @input square: boolean = false  Squares instead of dots
 */
const { width, height, input } = zoba;
const { gap, size } = input;
const [columns, rows] = [Math.floor(width / gap), Math.floor(height / gap)];
const [left, top] = [(width - columns * gap) / 2, (height - rows * gap) / 2];
const far = (x, y, cx, cy) => Math.hypot((x - cx) / width, (y - cy) / height);
const shapes = {
  wave: (x, y) => 0.5 + 0.5 * Math.sin((x * 0.8 + y * 0.6 + 40 * Math.sin(y / 90)) * ((2 * Math.PI) / size)),
  middle: (x, y) => 1 - Math.min(1, far(x, y, width / 2, height / 2) * 1.9),
  corner: (x, y) => 1 - Math.min(1, far(x, y, width, 0) * 1.05),
  below: (x, y) => (y / height) ** 1.6,
  hills: (x, y) => 0.5 + 0.75 * zoba.noise(x / size, y / size, 1),
};
let d = "";
for (let row = 0; row < rows; row += 1) {
  for (let column = 0; column < columns; column += 1) {
    const shift = input.turned && row % 2 === 1 ? gap / 2 : 0;
    if (shift > 0 && column === columns - 1) continue;
    const [x, y] = [left + (column + 0.5) * gap + shift, top + (row + 0.5) * gap];
    const part = Math.min(1, Math.max(0, shapes[input.shape](x, y)));
    const radius = (gap / 2) * (input.least + (input.most - input.least) * part);
    if (radius < 0.15) continue;
    const at = (value) => Math.round(value * 100) / 100;
    d += input.square
      ? `M${at(x - radius)} ${at(y - radius)}h${at(radius * 2)}v${at(radius * 2)}h${at(-radius * 2)}Z`
      : `M${at(x - radius)} ${at(y)}a${at(radius)} ${at(radius)} 0 1 0 ${at(radius * 2)} 0a${at(radius)} ${at(radius)} 0 1 0 ${at(-radius * 2)} 0Z`;
  }
}
return [d && { type: "path", d, fill: input.color }];
