/**
 * Screen
 * One ink that fades out in dots, as in offset and screen printing. For posters, covers and
 * the edge of a coloured field.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 paper;  // @color @default #F5F2EA @label The paper
uniform vec3 ink;    // @color @default #C9176C @label The ink
uniform float cell;  // @range 3, 60 @default 10 @label How coarse the dots are
uniform float angle; // @range 0, 90 @default 22 @label How the rows of dots are turned
uniform float way;   // @range 0, 360 @default 180 @label Where it gets denser, as on a clock
uniform float from;  // @range -0.5, 1 @default -0.1 @label How dense it begins
uniform float to;    // @range 0, 1.5 @default 1.05 @label How dense it ends

vec2 turned(vec2 at, float degrees) {
    float angle = radians(degrees);
    return vec2(at.x * cos(angle) + at.y * sin(angle), at.y * cos(angle) - at.x * sin(angle));
}

void main() {
    vec2 to_there = vec2(sin(radians(way)), cos(radians(way)));
    float span = abs(to_there.x) * u_resolution.x + abs(to_there.y) * u_resolution.y;
    float along = 0.5 + dot(gl_FragCoord.xy - 0.5 * u_resolution, to_there) / span;
    float cover = mix(from, to, along);
    vec2 at = turned(gl_FragCoord.xy, angle) / cell * 6.2831853;
    // Dots that grow until they touch, and then the gaps between them close.
    float hill = 0.5 + 0.25 * (cos(at.x) + cos(at.y));
    float soft = 1.6 / cell;
    float on = smoothstep(1.0 - cover - soft, 1.0 - cover + soft, hill);
    gl_FragColor = vec4(mix(paper, ink, on), 1.0);
}
