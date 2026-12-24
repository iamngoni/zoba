/**
 * Rays
 * Streaks of light that run across the dark at an angle, as when one drives at night.
 * Fast and loud: one hero, one poster.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 night;   // @color @default #0A0B14 @label The dark
uniform vec3 one;     // @color @default #2457F5 @label Light on one side
uniform vec3 two;     // @color @default #FF5A1F @label Light on the other
uniform vec3 core;    // @color @default #FFF3E0 @label The brightest
uniform float angle;  // @range -90, 90 @default 24 @label How steep they are
uniform float fine;   // @range 0.3, 4 @default 1 @label How fine they are
uniform float spread; // @range 0.2, 3 @default 1 @label How wide the bundle is
uniform float speed;  // @range 0, 4 @default 1 @label How fast it moves
uniform float grain;  // @range 0, 1 @default 0.35 @label Grain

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
    vec2 at = turned(gl_FragCoord.xy - 0.5 * u_resolution, angle) / length(u_resolution);
    float time = u_time * 0.08 * speed;
    float streaks = 0.0;
    float part = 0.6;
    for (int i = 0; i < 4; i++) {
        float n = float(i);
        streaks += part * hills(vec2(at.x * (0.9 + n * 0.7) - time * (1.0 + n), at.y * fine * (9.0 + n * n * 14.0) + n * 7.3));
        part *= 0.62;
    }
    streaks /= 1.4;
    float across = at.y / (0.26 * spread);
    float bundle = exp(-across * across) * (0.55 + 0.45 * hills(vec2(at.x * 2.0 - time, 3.0)));
    float light = smoothstep(0.42, 0.85, streaks) * bundle;
    vec3 color = night + mix(one, two, smoothstep(-0.7, 0.7, across + (streaks - 0.5) * 2.0)) * (light * 1.25 + bundle * 0.12);
    color += core * pow(light, 3.0) * 0.8;
    gl_FragColor = vec4(grainy(color, grain), 1.0);
}
