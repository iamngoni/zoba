/**
 * Candles
 * Prices as traders draw them: a bar from the first to the last price of a day, and a thin line
 * from the lowest to the highest. Without prices it makes some up.
 * @for script
 * @input open: numbers = []  The first price of each day
 * @input high: numbers = []  The highest
 * @input low: numbers = []  The lowest
 * @input close: numbers = []  The last
 * @input days: number = 32 [5, 120]  How many days to make up
 * @input up: color = $good or #1F9D61  Days that ended higher
 * @input down: color = $bad or #D64545  Days that ended lower
 * @input ink: color = $ink-soft or #6B7280  The prices
 * @input rule: color = $line or #E5E7EB  The lines across
 * @input before: string = ""  Stands before each price, such as $
 * @input last: boolean = true  Points out the last price
 * @input font: string = $font-mono or "JetBrains Mono"  The font of the prices
 * @input size: number = 11 [8, 20]  How large the prices are
 */
const { width, height, input } = zoba;
const { up, down, rule, size } = input;
const given = Math.min(input.open.length, input.close.length);
let price = 100;
const days = given > 0
  ? Array.from({ length: given }, (_, at) => {
      const [open, close] = [input.open[at], input.close[at]];
      return { open, close, high: input.high[at] ?? Math.max(open, close), low: input.low[at] ?? Math.min(open, close) };
    })
  : Array.from({ length: input.days }, (_, at) => {
      const open = price;
      const close = open + zoba.noise(at * 0.17, 8) * 3.4 + (Math.random() - 0.46) * 4.2;
      price = close;
      const wick = () => Math.random() ** 2 * 3.4;
      return { open, close, high: Math.max(open, close) + wick(), low: Math.min(open, close) - wick() };
    });
const text = (words, more) => ({ type: "text", text: words, font: input.font, size, lineHeight: 1.25, fill: input.ink, ...more });
const [least, most] = [Math.min(...days.map(({ low }) => low)), Math.max(...days.map(({ high }) => high))];
const ticks = zoba.ticks(least, most === least ? least + 1 : most, Math.max(2, Math.round(height / (size * 5))));
const digits = ticks.length > 1 && ticks[1] - ticks[0] < 1 ? 2 : 0;
const said = (value, places = digits) => `${input.before}${value.toLocaleString("en-US", { minimumFractionDigits: places, maximumFractionDigits: places })}`;
const last = days[days.length - 1];
const isUp = ({ open, close }) => close >= open;
const label = Math.max(...[...ticks.map((tick) => said(tick)), input.last ? said(last.close, 2) : ""].map((words) => (words ? zoba.measure(text(words)).w : 0)));
const right = width - label - size * 1.4;
const y = zoba.scale([least, most === least ? least + 1 : most], [height - size * 0.7, size * 0.7]);
const each = right / days.length;
const body = Math.max(1, each * 0.62);
const now = isUp(last) ? up : down;
return [
  ticks.map((tick) => [
    { type: "rect", x: 0, y: Math.round(y(tick)), w: right, h: 1, fill: rule },
    // Not where the last price is written
    !(input.last && Math.abs(y(tick) - y(last.close)) < size * 1.7) && text(said(tick), { x: width - label - size * 0.5, y: y(tick) - size * 0.625 }),
  ]),
  days.map((day, at) => {
    const fill = isUp(day) ? up : down;
    const middle = each * (at + 0.5);
    const [from, to] = [y(Math.max(day.open, day.close)), y(Math.min(day.open, day.close))];
    return [
      { type: "rect", x: middle - 0.5, y: y(day.high), w: 1, h: Math.max(1, y(day.low) - y(day.high)), fill },
      { type: "rect", x: middle - body / 2, y: from, w: body, h: Math.max(1, to - from), radius: Math.min(1.5, body / 4), fill },
    ];
  }),
  input.last && [
    { type: "path", d: zoba.line([[0, y(last.close)], [right, y(last.close)]]), stroke: { paint: now, width: 1, align: "center", dash: [3, 4] } },
    { type: "rect", x: width - label - size, y: y(last.close) - size * 0.9, w: label + size, h: size * 1.8, radius: 4, fill: now },
    text(said(last.close, 2), { x: width - label - size * 0.5, y: y(last.close) - size * 0.625, fill: zoba.inkOn(now) }),
  ],
];
