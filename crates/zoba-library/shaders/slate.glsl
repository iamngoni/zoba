/**
 * Slate
 * A blackboard that was wiped with a dry cloth. For lessons, menus and drawings in chalk.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 board;  // @color @default #1F2B28 @label The board
uniform vec3 chalk;  // @color @default #F4F1E6 @label The chalk
uniform float wiped; // @range 0, 1 @default 0.5 @label How much is left from wiping
uniform float dust;  // @range 0, 1 @default 0.3 @label Dust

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

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

void main() {
    vec2 at = gl_FragCoord.xy;
    float left_ = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        // Each sweep of the cloth is a wide arc.
        vec2 own = turned(at + n * 210.0, 18.0 * sin(at.x * 0.004 + n * 2.0) - 14.0 + n * 26.0);
        float sweep = smoothstep(0.35, 0.8, hills(own * vec2(0.003, 0.011) + n * 5.0));
        left_ += sweep * (0.35 + 0.65 * hills(own * vec2(0.012, 0.55))) * 0.4;
    }
    float cloud = layers(at * 0.01);
    float speck = step(0.996, chance(floor(at / 1.4))) * chance(floor(at / 1.4) + 6.0);
    float on = wiped * 0.24 * left_ * (0.4 + cloud) + dust * (0.5 * speck + 0.05 * cloud);
    gl_FragColor = vec4(mix(board * (0.94 + 0.12 * cloud), chalk, clamp(on, 0.0, 1.0)), 1.0);
}
