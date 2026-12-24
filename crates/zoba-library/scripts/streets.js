/**
 * City map
 * A made-up town with streets, parks and a river, and a way through it if you like. For delivery,
 * travel and property screens until there is a real map.
 * @for script
 * @input place: number = 1 [0, 500]  Which town
 * @input block: number = 74 [30, 240]  How large a block is
 * @input turn: number = -14 [-45, 45]  How the streets are turned, in degrees
 * @input river: boolean = true  A river runs through it
 * @input route: boolean = true  A way from one place to another
 * @input color: color = $accent or #2F6BFF  The way
 * @input ground: color = $sunken or #ECEAE4  The blocks
 * @input street: color = $surface or #FFFFFF  The streets
 * @input park: color = #CFE3C6  The parks
 * @input water: color = #BBD9EC  The river
 */
const { width, height, input } = zoba;
const { block, place } = input;
// Its own chance, so that the same town is the same everywhere
let state = Math.floor(place * 7919 + 13) >>> 0;
const chance = () => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) / 16777216;
};
for (let at = 0; at < 5; at += 1) chance();

// Streets run through a square that covers everything however it is turned.
const reach = Math.hypot(width, height) / 2 + block;
const cuts = () => {
  const all = [-reach];
  while (all[all.length - 1] < reach) all.push(all[all.length - 1] + block * (0.62 + chance() * 0.85));
  return all;
};
const [down, across] = [cuts(), cuts()];
const angle = (input.turn * Math.PI) / 180;
const turned = ([x, y]) => [width / 2 + x * Math.cos(angle) - y * Math.sin(angle), height / 2 + x * Math.sin(angle) + y * Math.cos(angle)];
const bend = ([x, y]) => [x + Math.sin(y / (block * 4.1) + place) * block * 0.16, y + Math.sin(x / (block * 4.7) + place * 2) * block * 0.16];
const at = (column, row) => turned(bend([down[column], across[row]]));
const isMain = (index) => index % 4 === 1;
const street = (points, wide, paint) => ({ type: "path", d: points, stroke: { paint, width: wide, align: "center", cap: "round", join: "round" } });

// Two blocks here and there have no street between them.
const gone = new Set();
for (let column = 0; column < down.length; column += 1) {
  for (let row = 0; row < across.length; row += 1) {
    if (!isMain(column) && chance() < 0.17) gone.add(`v${column}/${row}`);
    if (!isMain(row) && chance() < 0.17) gone.add(`h${column}/${row}`);
  }
}
const lanes = { main: "", side: "" };
const drawn = (isDown) => {
  const [lines, stops] = isDown ? [down, across] : [across, down];
  lines.forEach((_, line) => {
    let run = [];
    const end = () => {
      if (run.length > 1) lanes[isMain(line) ? "main" : "side"] += zoba.line(run);
      run = [];
    };
    stops.forEach((__, stop) => {
      run.push(isDown ? at(line, stop) : at(stop, line));
      if (gone.has(isDown ? `v${line}/${stop}` : `h${stop}/${line}`)) end();
    });
    end();
  });
};
drawn(true);
drawn(false);

const parks = [];
for (let column = 0; column + 1 < down.length; column += 1) {
  for (let row = 0; row + 1 < across.length; row += 1) {
    if (chance() < 0.075) {
      const [w, h] = [chance() < 0.35 ? 2 : 1, chance() < 0.35 ? 2 : 1];
      const corners = [at(column, row), at(Math.min(down.length - 1, column + w), row), at(Math.min(down.length - 1, column + w), Math.min(across.length - 1, row + h)), at(column, Math.min(across.length - 1, row + h))];
      parks.push(zoba.line(corners, true));
    }
  }
}

const side = Math.max(2.5, block * 0.085);
const bank = (0.2 + chance() * 0.6) * width;
const river = Array.from({ length: 9 }, (_, step) => {
  const y = -block + ((height + block * 2) * step) / 8;
  return [bank + (y - height / 2) * (chance() * 0.1 + 0.35) + Math.sin(step * 0.9 + place) * block * 0.9, y];
});

// The way keeps to streets that are there: up or across, one block at a time.
const inView = ([x, y]) => x > width * 0.1 && x < width * 0.9 && y > height * 0.14 && y < height * 0.86;
const spots = down.flatMap((_, column) => across.map((__, row) => ({ column, row, point: at(column, row) }))).filter(({ point }) => inView(point));
let way = [];
if (input.route && spots.length > 1) {
  const by = (score) => spots.reduce((best, spot) => (score(spot.point) > score(best.point) ? spot : best));
  const [start, goal] = [by(([x, y]) => y / height - x / width), by(([x, y]) => x / width - y / height)];
  const key = ({ column, row }) => `${column}/${row}`;
  const from = new Map([[key(start), null]]);
  const queue = [start];
  while (queue.length > 0 && !from.has(key(goal))) {
    const here = queue.shift();
    const { column, row } = here;
    const next = [
      !gone.has(`h${column}/${row}`) && { column: column + 1, row },
      column > 0 && !gone.has(`h${column - 1}/${row}`) && { column: column - 1, row },
      !gone.has(`v${column}/${row}`) && { column, row: row + 1 },
      row > 0 && !gone.has(`v${column}/${row - 1}`) && { column, row: row - 1 },
    ].filter((spot) => spot && spot.column < down.length && spot.row < across.length);
    // Turns now and then, instead of one long corner
    if ((column + row) % 2 === 0) next.reverse();
    for (const spot of next) {
      if (from.has(key(spot))) continue;
      from.set(key(spot), here);
      queue.push(spot);
    }
  }
  for (let spot = from.has(key(goal)) ? goal : null; spot; spot = from.get(key(spot))) way.unshift(at(spot.column, spot.row));
}
const pin = way[way.length - 1];
const mark = Math.max(18, side * 5);
return [{
  type: "frame",
  w: width,
  h: height,
  clip: true,
  fill: input.ground,
  children: [
    parks.length > 0 && { type: "path", name: "Parks", d: parks.join(""), fill: input.park },
    input.river && { ...street(zoba.curve(river), block * 0.62, input.water), name: "River" },
    { ...street(lanes.side, side, input.street), name: "Streets" },
    { ...street(lanes.main, side * 2, input.street), name: "Main streets" },
    way.length > 1 && [
      { ...street(zoba.line(way), side * 1.7, input.color), name: "Way" },
      { type: "ellipse", x: way[0][0] - mark * 0.32, y: way[0][1] - mark * 0.32, w: mark * 0.64, h: mark * 0.64, fill: "#FFFFFF", stroke: { paint: input.color, width: mark * 0.18, align: "inside" } },
      {
        type: "path",
        name: "Pin",
        x: pin[0] - mark * 0.5,
        y: pin[1] - mark * 1.25,
        w: mark,
        h: mark * 1.27,
        d: "M12 0C5.4 0 0 5.3 0 11.8 0 20.2 12 30.5 12 30.5S24 20.2 24 11.8C24 5.3 18.6 0 12 0Z",
        fill: input.color,
        effects: [{ effect: "shadow", x: 0, y: 2, blur: 6, color: "#00000040" }],
      },
      { type: "ellipse", x: pin[0] - mark * 0.17, y: pin[1] - mark * 0.93, w: mark * 0.34, h: mark * 0.34, fill: "#FFFFFF" },
    ],
  ].flat().filter(Boolean),
}];
