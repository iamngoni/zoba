/**
 * Film
 * A photograph from an old camera: light that leaked in, grain, dust and blacks that aren't
 * quite black.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform vec3 leak;         // @color @default #FF6A2B @label The light that leaked in
uniform float amount;      // @range 0, 1 @default 0.5 @label How much of it
uniform float place;       // @range 0, 10 @default 2 @label Where it leaked in
uniform float faded;       // @range 0, 1 @default 0.5 @label How faded it is
uniform float grain;       // @range 0, 1 @default 0.5 @label Grain
uniform float dust;        // @range 0, 1 @default 0.3 @label Dust and scratches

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

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

void main() {
    vec2 at = gl_FragCoord.xy / u_resolution;
    vec4 own = texture2D(picture, at);
    vec3 color = own.rgb / max(own.a, 0.001);
    // Blacks lift, lights turn warm, and the corners darken.
    color = mix(color, color * vec3(0.9, 0.84, 0.74) + vec3(0.085, 0.07, 0.085), faded);
    color *= 1.0 - 0.35 * faded * smoothstep(0.45, 1.0, length(at - 0.5) * 1.25);
    float side = turned(at - 0.5, place * 47.0).x;
    float wave = hills(at * vec2(1.4, 2.6) + place * 3.7);
    float light = smoothstep(-0.02, 0.5, side + (wave - 0.5) * 0.6) * min(amount * 1.5, 1.0);
    vec3 shine = mix(leak, vec3(1.0, 0.86, 0.6), smoothstep(0.55, 1.0, light));
    color = 1.0 - (1.0 - color) * (1.0 - shine * light);
    vec2 bit = gl_FragCoord.xy / 9.0;
    vec2 cell = floor(bit);
    float speck = step(0.994, chance(cell + place)) * smoothstep(0.22, 0.05, length(bit - cell - 0.3 - 0.4 * chance(cell + 4.0)));
    float lane = floor(gl_FragCoord.x / 1.2);
    float scratch = step(0.9965, chance(vec2(lane, place))) * step(0.35, hills(vec2(lane, gl_FragCoord.y * 0.008)));
    color = mix(color, vec3(0.96, 0.93, 0.86), dust * max(speck, scratch * 0.4));
    gl_FragColor = vec4(grainy(color, grain * 1.2) * own.a, own.a);
}
