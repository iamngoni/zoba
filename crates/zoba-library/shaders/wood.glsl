/**
 * Wood
 * A planed board with its rings and pores. For tables under food, walnut sides of a radio,
 * frames and signs.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 color;   // @color @default #C08A54 @label The wood
uniform vec3 dark;    // @color @default #6E3F1E @label Its rings
uniform float rings;  // @range 0, 1 @default 0.6 @label How clear the rings are
uniform float pores;  // @range 0, 1 @default 0.5 @label How clear the pores are
uniform float scale;  // @range 0.3, 4 @default 1 @label How large all of it is
uniform bool upright; // @default false @label The grain runs from above to below

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Smooth hills from 0 to 1, about one to a unit.
float hills(vec2 at) {
    vec2 cell = floor(at);
    vec2 part = at - cell;
    part = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    float low = mix(chance(cell), chance(cell + vec2(1.0, 0.0)), part.x);
    float high = mix(chance(cell + vec2(0.0, 1.0)), chance(cell + vec2(1.0, 1.0)), part.x);
    return mix(low, high, part.y);
}

// Hills with smaller hills on them.
float layers(vec2 at) {
    float sum = 0.0;
    float part = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += part * hills(at);
        at = vec2(at.x * 1.6 - at.y * 1.2, at.x * 1.2 + at.y * 1.6) + 17.3;
        part *= 0.5;
    }
    return sum / 0.9375;
}

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

void main() {
    vec2 at = (upright ? gl_FragCoord.yx : gl_FragCoord.xy) / (240.0 * scale);
    // A board is a cut along a trunk that isn't quite straight.
    float bend = layers(vec2(at.x * 0.7, at.y * 1.6)) - 0.5;
    float heart = 0.35 + 0.25 * sin(at.x * 0.9 + 1.0) + bend * 0.7;
    float far = length(vec2(at.y - heart, 0.22 + 0.1 * hills(vec2(at.x * 1.3, 2.0))));
    float ring = far * 11.0 + 0.35 * bend;
    float year = fract(ring);
    // Summer wood gets darker slowly, and stops at once.
    float tone = smoothstep(0.0, 0.8, year) * (1.0 - smoothstep(0.86, 1.0, year));
    tone *= 0.55 + 0.6 * chance(vec2(floor(ring), 4.0));
    float fine = hills(vec2(at.x * 7.0, at.y * 260.0)) - 0.5;
    float pore = smoothstep(0.74, 0.95, hills(vec2(at.x * 16.0, at.y * 330.0) + 3.0));
    vec3 own = blend(color, dark, rings * tone * 0.8 + fine * 0.14);
    own *= 1.0 - pores * 0.32 * pore;
    own *= 1.0 + 0.1 * (layers(at * vec2(1.0, 3.0) + 20.0) - 0.5);
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
