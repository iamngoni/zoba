/**
 * Paper
 * Uncoated paper with fibres and a soft mottle. For sheets, cards, tickets, labels and
 * letters.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 color;   // @color @default #F3EEE3 @label The paper
uniform float fibres; // @range 0, 1 @default 0.5 @label How many fibres show
uniform float mottle; // @range 0, 1 @default 0.5 @label How uneven its colour is
uniform float tooth;  // @range 0, 1 @default 0.5 @label How rough it is
uniform float scale;  // @range 0.3, 4 @default 1 @label How large all of it is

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
    vec2 at = gl_FragCoord.xy / scale;
    float cloud = layers(at * 0.014) - 0.5;
    float rough = layers(at * 0.42 + 40.0) - layers(at * 0.42 + 40.0 + vec2(0.35, -0.35));
    float hairs = 0.0;
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        // Each kind of fibre has a direction that wanders.
        vec2 own = turned(at + n * 131.0, n * 63.0 + 70.0 * hills(at * 0.012 + n * 9.0));
        hairs += smoothstep(0.84, 0.98, hills(own * vec2(0.05, 0.85)));
    }
    float light = 1.0 + cloud * 0.13 * mottle + rough * 0.3 * tooth - hairs * 0.075 * fibres;
    gl_FragColor = vec4(clamp(color * light, 0.0, 1.0), 1.0);
}
