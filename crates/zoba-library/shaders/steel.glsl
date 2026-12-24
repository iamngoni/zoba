/**
 * Steel
 * Brushed metal with a band of light on it. For devices, plates, knobs and signs.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 color;   // @color @default #B9BEC4 @label The metal
uniform float brush;  // @range 0, 1 @default 0.6 @label How clear the brush strokes are
uniform float shine;  // @range 0, 1 @default 0.6 @label How much it shines
uniform float place;  // @range 0, 1 @default 0.35 @label Where the light is
uniform bool upright; // @default false @label Brushed from above to below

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

void main() {
    vec2 at = upright ? gl_FragCoord.yx : gl_FragCoord.xy;
    vec2 size = upright ? u_resolution.yx : u_resolution;
    float strokes = 0.45 * hills(vec2(at.x * 0.012, at.y * 1.1)) + 0.35 * hills(vec2(at.x * 0.04, at.y * 2.3) + 7.0);
    strokes += 0.2 * chance(vec2(floor(at.x * 0.02), floor(at.y * 2.0)));
    float band = at.x / size.x - place + (strokes - 0.5) * 0.06;
    float light = exp(-band * band * 26.0) + 0.4 * exp(-pow(band - 0.55, 2.0) * 90.0) + 0.4 * exp(-pow(band + 0.5, 2.0) * 90.0);
    vec3 own = color * (0.8 + brush * 0.42 * (strokes - 0.5));
    own += (vec3(1.0) - own) * light * shine * (0.55 + 0.5 * brush * strokes);
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
