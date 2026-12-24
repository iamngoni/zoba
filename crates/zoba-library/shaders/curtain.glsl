/**
 * Curtain
 * Northern lights over still water. For one tall hero or cover, not for a tool.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 night;   // @color @default #060A18 @label The sky
uniform vec3 light;   // @color @default #5FE8B0 @label Low in the light
uniform vec3 high;    // @color @default #6A5BFF @label High up in it
uniform float sea;    // @range 0, 0.6 @default 0.22 @label Where the water begins
uniform float tall;   // @range 0.3, 3 @default 1 @label How high it reaches
uniform float speed;  // @range 0, 3 @default 1 @label How fast it moves
uniform float stars;  // @range 0, 1 @default 0.4 @label Stars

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

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

void main() {
    vec2 at = gl_FragCoord.xy / u_resolution;
    float wide = u_resolution.x / u_resolution.y;
    float time = u_time * 0.05 * speed;
    float is_water = step(at.y, sea);
    if (at.y < sea) {
        // What is above, upside down and a little unsteady.
        float down = sea - at.y;
        at.x += (hills(vec2(at.x * 40.0, down * 160.0 - time * 8.0)) - 0.5) * 0.02 * (0.3 + down * 6.0);
        at.y = sea + down * 1.25;
    }
    float x = at.x * wide;
    vec3 color = night * (1.0 + 0.8 * (1.0 - at.y));
    vec2 speck = floor(gl_FragCoord.xy / 1.5);
    color += stars * (1.0 - is_water) * step(0.998, chance(speck)) * chance(speck + 5.0);
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        float foot = sea + 0.1 + n * 0.09 + 0.07 * sin(x * (1.6 + n * 0.7) + time * (2.0 + n) + n * 2.1);
        float up = at.y - foot;
        float threads = 0.45 + 0.55 * hills(vec2(x * (26.0 + n * 17.0) + sin(at.y * 5.0 + n) * 0.8, time * 3.0 + n * 9.0));
        float strong = smoothstep(0.25, 0.8, hills(vec2(x * 1.4 - time * 1.5 + n * 5.0, n * 3.7)));
        float shine = smoothstep(-0.015, 0.03, up) * exp(-max(up, 0.0) * 5.2 / tall) * threads * strong;
        color += blend(light, high, up * 2.6 / tall) * shine * (0.85 - n * 0.18);
    }
    color *= 1.0 - 0.55 * is_water;
    gl_FragColor = vec4(grainy(color, 0.15), 1.0);
}
