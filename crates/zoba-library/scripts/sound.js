/**
 * Sound
 * A recording as bars, with what has been heard in colour. For players, voice messages and
 * podcasts.
 * @for script
 * @input values: numbers = []  How loud each bar is, from 0 to 1. Empty to make some up
 * @input played: number = 0.4 [0, 1, 0.01]  How much has been heard
 * @input color: color = $accent or #2F6BFF  What has been heard
 * @input rest: color = $line or #D5D9E0  What hasn't
 * @input bar: number = 3 [1, 20]  How wide a bar is
 * @input gap: number = 3 [0, 20]  How much room is between two
 * @input middle: boolean = true  The bars grow both ways from the middle
 */
const { width, height, input } = zoba;
const { bar, gap } = input;
const count = Math.max(1, Math.floor((width + gap) / (bar + gap)));
const loud = (at) => {
  if (input.values.length > 0) {
    return input.values[Math.min(input.values.length - 1, Math.floor((at / count) * input.values.length))];
  }
  // Words with pauses between them
  const phrase = Math.max(0, zoba.noise(at * 0.07, 1) + 0.42);
  return 0.08 + 0.92 * Math.min(1, phrase * (0.5 + 0.9 * Math.random()));
};
const over = (width - (count * (bar + gap) - gap)) / 2;
return Array.from({ length: count }, (_, at) => {
  const tall = Math.max(bar, height * Math.min(1, Math.max(0, loud(at))));
  return {
    type: "rect",
    x: over + at * (bar + gap),
    y: input.middle ? (height - tall) / 2 : height - tall,
    w: bar,
    h: tall,
    radius: bar / 2,
    fill: (at + 0.5) / count <= input.played ? input.color : input.rest,
  };
});
