/**
 * Folds
 * Cloth that falls in soft folds, with light on them. For a wide hero, a cover, something
 * precious or something to wear.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 deep;    // @color @default #3A0E1C @label In the folds
uniform vec3 color;   // @color @default #A3213F @label The cloth
uniform vec3 light;   // @color @default #F6C9B8 @label Where the light falls
uniform float scale;  // @range 0.3, 4 @default 1 @label How large the folds are
uniform float angle;  // @range 0, 180 @default 30 @label Which way they run
uniform float sheen;  // @range 0, 1 @default 0.6 @label How much it shines
uniform float speed;  // @range 0, 3 @default 0.6 @label How fast it moves
uniform float grain;  // @range 0, 1 @default 0.2 @label Grain

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

float cloth(vec2 at, float time) {
    float bend = 1.1 * sin(at.y * 0.8 + time) + 0.5 * sin(at.y * 1.9 - at.x * 0.6 + time * 1.4 + 2.0);
    float across = at.x + bend;
    // Large folds, with smaller ones that run into them.
    float fold = sin(across * 1.5) + 0.42 * sin(across * 3.3 + at.y * 1.2 + 1.0);
    return fold + 0.16 * sin(across * 7.1 - at.y * 2.3 + 0.7 * sin(at.y * 3.0));
}

void main() {
    vec2 at = turned(gl_FragCoord.xy - 0.5 * u_resolution, angle) / (74.0 * scale);
    float time = u_time * 0.12 * speed;
    float here = cloth(at, time);
    // How steep it is towards the light, which comes from the left.
    float slope = (here - cloth(at + vec2(0.06, 0.02), time)) / 0.06;
    float height = 0.5 + here * 0.32;
    vec3 own = blend(deep, color, smoothstep(-0.1, 0.85, height + slope * 0.12));
    float bright = smoothstep(0.5, 3.1, slope * 0.8 + height);
    own = blend(own, light, sheen * bright);
    own *= 1.0 - 0.45 * smoothstep(0.2, 2.6, -slope);
    gl_FragColor = vec4(grainy(own, grain), 1.0);
}
