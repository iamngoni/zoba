/**
 * Heat map
 * Small squares that are darker where there is more: a year of days, or hours of a week. Without
 * values it makes some up.
 * @for script
 * @input values: numbers = []  How much each square has, down each column first
 * @input columns: number = 26 [2, 60]  How many columns there are
 * @input rows: number = 7 [1, 24]  How many rows
 * @input color: color = $accent or #2F6BFF  The fullest squares
 * @input empty: color = $line or #EDEFF2  Those with nothing
 * @input tones: number = 4 [2, 8]  How many tones there are above nothing
 * @input gap: number = 3 [0, 12]  How much room is between them
 * @input radius: number = 3 [0, 20]  How round they are
 * @input down: string = ""  Names of the rows, with commas between them
 * @input across: string = ""  Names above the columns, spread out evenly
 * @input ink: color = $ink-soft or #6B7280  The names
 * @input font: string = $font-text or "Inter"  The font of the names
 * @input size: number = 11 [7, 20]  How large the names are
 */
const { width, height, input } = zoba;
const { columns, rows, gap, tones, size } = input;
const count = columns * rows;
const text = (words) => ({ type: "text", text: words, font: input.font, size, lineHeight: 1.25, fill: input.ink });
const list = (words) => words.split(",").map((word) => word.trim());
const [down, across] = [list(input.down), list(input.across)];
const left = Math.max(0, ...down.map((name) => (name ? zoba.measure(text(name)).w + size * 0.8 : 0)));
const top = across.some(Boolean) ? size * 1.9 : 0;
const cell = Math.min((width - left + gap) / columns, (height - top + gap) / rows);
const side = Math.max(1, cell - gap);
const values = input.values.length > 0
  ? input.values
  : Array.from({ length: count }, (_, at) => {
      const week = Math.floor(at / rows);
      const rhythm = zoba.noise(week * 0.22, 3) + 0.35 - (at % rows >= rows - 2 ? 0.45 : 0);
      return Math.max(0, Math.round((rhythm + (Math.random() - 0.45) * 0.9) * 10));
    });
const most = Math.max(1, ...values);
return [
  across.map((name, at) => name && { ...text(name), x: left + (cell * columns * at) / across.length, y: 0 }),
  down.map((name, at) => name && at < rows && { ...text(name), x: 0, y: top + cell * at + (side - size * 1.25) / 2 }),
  Array.from({ length: count }, (_, at) => {
    const value = values[at] ?? 0;
    const tone = value <= 0 ? 0 : Math.max(1, Math.ceil((value / most) * tones));
    return {
      type: "rect",
      x: left + Math.floor(at / rows) * cell,
      y: top + (at % rows) * cell,
      w: side,
      h: side,
      radius: Math.min(input.radius, side / 2),
      fill: tone === 0 ? input.empty : zoba.mix(input.empty, input.color, 0.16 + (0.84 * tone) / tones),
    };
  }),
];
