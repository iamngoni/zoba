/**
 * Plaster
 * A wall that somebody smoothed by hand: plaster, clay, stone or concrete, by its colour.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 color;   // @color @default #D9CFC2 @label The wall
uniform float depth;  // @range 0, 1 @default 0.5 @label How uneven it is
uniform float scale;  // @range 0.3, 4 @default 1 @label How large the strokes are
uniform float specks; // @range 0, 1 @default 0.2 @label Grains in it
uniform float angle;  // @range 0, 360 @default 315 @label From where the light comes, as on a clock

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

float height(vec2 at) {
    // Broad strokes one way, and a finer surface on them.
    float stroke = hills(vec2(at.x * 0.5 + at.y * 0.8, at.y * 0.45 - at.x * 0.1) + 3.0 * hills(at * 0.35));
    return 0.65 * stroke + 0.5 * layers(at * 1.6);
}

void main() {
    vec2 at = gl_FragCoord.xy / (46.0 * scale);
    vec2 way = vec2(sin(radians(angle)), cos(radians(angle)));
    float slope = (height(at) - height(at + way * 0.05)) / 0.05;
    float light = 1.0 + depth * (slope * 0.16 + (layers(at * 0.3 + 8.0) - 0.5) * 0.22);
    vec2 grain = floor(gl_FragCoord.xy / 1.3);
    float speck = step(0.985, chance(grain)) * (chance(grain + 3.0) - 0.6);
    gl_FragColor = vec4(clamp(color * (light + speck * 0.7 * specks), 0.0, 1.0), 1.0);
}
