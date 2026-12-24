/**
 * Enamel
 * Shiny paint in a metal rim, like on a badge or a street sign.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #C5283D @label The paint
uniform vec3 metal;      // @color @default #D8B26A @label The rim
uniform float rim;       // @range 0, 30 @default 5 @label How wide the rim is
uniform float shine;     // @range 0, 1 @default 0.6 @label How much it shines
uniform float flecks;    // @range 0, 1 @default 0.2 @label Glitter in the paint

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

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec3 field = inside();
    float in_paint = smoothstep(rim - 0.7, rim + 0.7, field.r);
    float across = clamp(field.r / max(rim, 0.01), 0.0, 1.0);
    // The rim is round, so its light moves from the outer to the inner side.
    float up = -field.b * (1.0 - across * 2.0);
    vec3 edge = blend(metal * 0.42, metal, smoothstep(-0.8, 0.2, up));
    edge = blend(edge, vec3(1.0, 0.98, 0.9), 0.85 * smoothstep(0.25, 0.95, up));
    float deep = clamp((field.r - rim) / 10.0, 0.0, 1.0);
    vec3 paint = blend(color * 0.6, color, 0.35 + 0.65 * deep);
    float bright = chance(floor(gl_FragCoord.xy / 1.6));
    paint += flecks * step(0.985, bright) * (0.25 + 0.5 * hills(gl_FragCoord.xy * 0.02));
    vec2 at = gl_FragCoord.xy / u_resolution;
    float sheet = smoothstep(0.0, 0.03, at.y - 0.55 - 0.1 * sin(at.x * 3.1) + 0.12 * at.x) * smoothstep(1.3, 0.5, at.y);
    paint = blend(paint, vec3(1.0), shine * (0.2 * sheet + 0.55 * smoothstep(0.55, 0.95, -field.b) * (1.0 - deep) * smoothstep(0.0, 0.25, deep)));
    gl_FragColor = vec4(clamp(mix(edge, paint, in_paint), 0.0, 1.0), 1.0);
}
