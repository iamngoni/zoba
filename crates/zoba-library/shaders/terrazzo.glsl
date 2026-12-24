/**
 * Terrazzo
 * Chips of stone in a smooth floor. For counters, cards and covers, in three colours of the
 * palette.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 ground; // @color @default #EFEAE2 @label The floor
uniform vec3 one;    // @color @default #B8522E @label Chips
uniform vec3 two;    // @color @default #2F6B5A @label More chips
uniform vec3 three;  // @color @default #D9A441 @label And others
uniform float size;  // @range 8, 160 @default 40 @label How large the chips are
uniform float many;  // @range 0, 1 @default 0.6 @label How many there are

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Chips of one size, laid over what is there.
vec3 laid(vec3 color, vec2 at, float part, float soft) {
    vec2 cell = floor(at);
    vec2 own = at - cell;
    float first = 9.0;
    float second = 9.0;
    vec2 stone = vec2(0.0);
    for (int y = -1; y < 2; y++) {
        for (int x = -1; x < 2; x++) {
            vec2 near = vec2(float(x), float(y));
            vec2 to = near + 0.15 + 0.7 * vec2(chance(cell + near), chance(cell + near + 31.0)) - own;
            // Straight sides, like something that was broken.
            float far = max(abs(to.x * 0.9 + to.y * 0.35), abs(to.y * 0.95 - to.x * 0.4)) + 0.25 * length(to);
            if (far < first) {
                second = first;
                first = far;
                stone = cell + near;
            } else if (far < second) {
                second = far;
            }
        }
    }
    float is_there = step(chance(stone + 7.0), part);
    float edge = second - first - 0.1 - 0.22 * chance(stone + 13.0);
    float pick = chance(stone + 19.0);
    vec3 chip = pick < 0.4 ? one : (pick < 0.72 ? two : three);
    chip *= 0.9 + 0.2 * chance(stone + 23.0);
    return mix(color, chip, smoothstep(0.0, soft, edge) * is_there);
}

void main() {
    vec2 at = gl_FragCoord.xy / size;
    vec3 color = ground * (0.985 + 0.03 * chance(floor(gl_FragCoord.xy / 1.5)));
    color = laid(color, at * 3.1 + 50.0, many * 0.55, 3.1 / size);
    color = laid(color, at * 1.7 + 20.0, many * 0.65, 1.7 / size);
    color = laid(color, at, many * 0.8, 1.0 / size);
    gl_FragColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
