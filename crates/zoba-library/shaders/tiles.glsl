/**
 * Tiles
 * Flat shapes in rows: circles, squares, diamonds or hexagons. Crisp at any size, for
 * packaging, covers and playful grounds.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 ground;  // @color @default #F7C614 @label Between them
uniform vec3 shape;   // @color @default #14110A @label The shapes
uniform float sort;   // @range 0, 3 @default 0 @label 0 circles, 1 squares, 2 diamonds, 3 hexagons
uniform float cell;   // @range 6, 240 @default 56 @label How far apart they are
uniform float gap;    // @range 0, 0.9 @default 0.25 @label How much room is between them
uniform float swell;  // @range 0, 1 @default 0 @label How much their sizes differ, in waves
uniform float angle;  // @range 0, 90 @default 0 @label How much it is turned
uniform bool stagger; // @default true @label Every second row is moved by half

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

void main() {
    vec2 at = turned(gl_FragCoord.xy - 0.5 * u_resolution, angle) / cell;
    bool is_hex = sort > 2.5;
    if (is_hex) at.y /= 0.8660254;
    vec2 place = floor(at);
    if (stagger || is_hex) {
        at.x += 0.5 * mod(place.y, 2.0);
        place = floor(at);
    }
    vec2 own = at - place - 0.5;
    if (is_hex) own.y *= 0.8660254;
    float wave = 0.5 + 0.5 * sin(place.x * 0.55 + place.y * 0.4);
    float size = 0.5 * (1.0 - gap) * mix(1.0, 0.2 + 0.8 * wave, swell);
    vec2 away = abs(own);
    float far = length(own) - size;
    if (sort > 0.5) far = max(away.x, away.y) - size;
    if (sort > 1.5) far = (away.x + away.y - size) * 0.7071;
    if (is_hex) far = max(away.x, away.x * 0.5 + away.y * 0.8660254) - size;
    float soft = 0.6 / cell;
    gl_FragColor = vec4(mix(shape, ground, smoothstep(-soft, soft, far)), 1.0);
}
