/**
 * Overprint
 * A photograph from two plates, a pink and a blue, that don't quite meet: a cheap printing
 * machine at its best.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform vec3 paper;        // @color @default #F5F2EA @label The paper
uniform vec3 one;          // @color @default #FF4F9A @label The first ink
uniform vec3 two;          // @color @default #2B3FA8 @label The second ink
uniform float cell;        // @range 2, 24 @default 5 @label How coarse the dots are
uniform float miss;        // @range 0, 20 @default 3 @label How far the second plate is off
uniform float grain;       // @range 0, 1 @default 0.4 @label How uneven the ink is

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

float brightness(vec3 color) {
    return dot(color, vec3(0.299, 0.587, 0.114));
}

float plate(vec2 at, float angle, float from, float to) {
    vec2 own = turned(at, angle) / cell;
    vec2 middle = turned((floor(own) + 0.5) * cell, -angle);
    vec4 there = texture2D(picture, clamp(middle / u_resolution, 0.0, 1.0));
    float tone = smoothstep(from, to, brightness(there.rgb / max(there.a, 0.001)));
    vec2 way = (fract(own) - 0.5) * 6.2831853;
    float hill = 0.5 + 0.25 * (cos(way.x) + cos(way.y));
    float soft = 1.5 / cell;
    return smoothstep(tone - soft, tone + soft, hill) * step(tone, 0.99);
}

void main() {
    vec2 at = gl_FragCoord.xy;
    // The pink plate has the middle tones, the blue one the shadows.
    float first = plate(at, 18.0, 0.1, 0.98);
    float second = plate(at + vec2(miss, -miss * 0.6), 63.0, 0.0, 0.62);
    first *= 1.0 - grain * 0.45 * hills(at * 0.5);
    second *= 1.0 - grain * 0.35 * hills(at * 0.55 + 40.0);
    vec3 color = paper * mix(vec3(1.0), one, first) * mix(vec3(1.0), two, second);
    float alpha = texture2D(picture, at / u_resolution).a;
    gl_FragColor = vec4(color * alpha, alpha);
}
