/**
 * Foil
 * Holographic foil, as on tickets and trading cards: all colours, in bands that lie across
 * it.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #D7D9E6 @label The foil
uniform float strength;  // @range 0, 1 @default 0.7 @label How strong its colours are
uniform float size;      // @range 20, 600 @default 150 @label How wide a band is
uniform float angle;     // @range 0, 180 @default 28 @label How the bands lie
uniform float creased;   // @range 0, 1 @default 0.4 @label How creased it is
uniform float place;     // @range 0, 1 @default 0 @label Moves the colours along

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

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec2 at = turned(gl_FragCoord.xy, angle) / size;
    vec2 cell = gl_FragCoord.xy / (size * 0.3);
    float crease = abs(hills(cell) - 0.5) + 0.5 * abs(hills(turned(cell, 40.0) * 1.9 + 8.0) - 0.5);
    float wave = at.x + place + creased * crease * 1.3 + 0.12 * sin(at.y * 2.3);
    vec3 play = 0.5 + 0.5 * cos(6.2831853 * (wave * 1.6 + vec3(0.0, 0.36, 0.69)));
    float light = 0.72 + 0.28 * sin(wave * 6.2831853 * 1.1 + 1.0);
    vec3 own = mix(color, 1.0 - (1.0 - color) * (1.0 - play * 0.5) - (1.0 - play) * 0.34, strength) * light;
    own += 0.45 * pow(0.5 + 0.5 * sin(wave * 6.2831853 * 0.8 + 2.2), 14.0);
    own += creased * 0.3 * (1.0 - smoothstep(0.0, 0.035, crease));
    own += 0.3 * (1.0 - smoothstep(0.4, 1.6, inside().r));
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
