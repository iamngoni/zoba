/**
 * Weathered
 * Old paint that has come off in places, first along the edges.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #2F6F73 @label The paint
uniform vec3 under;      // @color @default #B9A58A @label What is under it
uniform float amount;    // @range 0, 1 @default 0.45 @label How much has come off
uniform float size;      // @range 4, 120 @default 30 @label How large the bare places are
uniform float rust;      // @range 0, 1 @default 0.3 @label How dirty the bare places are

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
    vec2 at = gl_FragCoord.xy / size;
    float field = inside().r;
    float edge = 1.0 - smoothstep(0.0, size * 0.55, field);
    float rough = layers(at) * 0.72 + layers(at * 4.3 + 11.0) * 0.28;
    float limit = 0.24 + 0.36 * amount + edge * 0.17 * amount;
    float bare = 1.0 - smoothstep(limit - 0.012, limit + 0.012, rough);
    vec3 paint = color * (0.9 + 0.2 * layers(at * 0.6 + 40.0));
    // Fine cracks run through what is left.
    float crack = 1.0 - smoothstep(0.0, 0.016, abs(layers(at * 1.7 + 90.0) - 0.5));
    paint *= 1.0 - 0.3 * crack * smoothstep(limit + 0.16, limit, rough);
    vec3 wood = under * (0.82 + 0.3 * layers(vec2(at.x * 0.7, at.y * 6.0)));
    wood = blend(wood, vec3(0.42, 0.22, 0.1), rust * smoothstep(limit - 0.16, limit, rough) * 0.8);
    // The paint has a thickness: light on its lower edge, shadow below it.
    float lip = smoothstep(limit, limit + 0.02, rough) * (1.0 - smoothstep(limit + 0.02, limit + 0.05, rough));
    vec3 own = mix(paint, wood, bare);
    own += lip * 0.12 * (1.0 - bare);
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
