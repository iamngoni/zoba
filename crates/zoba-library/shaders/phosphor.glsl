/**
 * Phosphor
 * The glass of an old screen: glowing dots of red, green and blue, darker towards the corners.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform float cell;         // @range 2, 16 @default 4 @label How large a dot is
uniform float glow;         // @range 0, 2 @default 1 @label How bright it glows
uniform float fringe;       // @range 0, 8 @default 2 @label How far the colours are apart
uniform float round;        // @range 0, 1 @default 0.35 @label How much the glass bulges
uniform float strength;     // @range 0, 1 @default 0.6 @label How clear the dots are

vec3 behind(vec2 at) {
    vec4 own = texture2D(backdrop, clamp(at / u_resolution, 0.0, 1.0));
    return own.rgb / max(own.a, 0.001);
}

void main() {
    vec2 from = gl_FragCoord.xy / u_resolution - 0.5;
    vec2 bent = from * (1.0 + round * 0.55 * dot(from, from));
    vec2 at = (bent + 0.5) * u_resolution;
    vec2 pixel = (floor(at / cell) + 0.5) * cell;
    vec3 color;
    color.r = behind(pixel + vec2(fringe, 0.0)).r;
    color.g = behind(pixel).g;
    color.b = behind(pixel - vec2(fringe, 0.0)).b;
    vec3 halo = (behind(pixel + cell * 2.0) + behind(pixel - cell * 2.0) + behind(pixel + vec2(cell, -cell) * 2.0) + behind(pixel + vec2(-cell, cell) * 2.0)) * 0.25;
    color += halo * halo * glow * 0.45;
    // Three upright bars to a dot, and a dark line below it.
    vec2 part = fract(at / cell);
    vec3 bars = smoothstep(vec3(0.42), vec3(0.12), abs(part.xxx - vec3(0.17, 0.5, 0.83)));
    float line = smoothstep(0.0, 0.22, part.y) * smoothstep(1.0, 0.78, part.y);
    color *= mix(vec3(1.0), bars * (0.35 + 0.65 * line) * 1.7, strength);
    color *= 1.0 - 1.1 * round * dot(from, from) * 2.0;
    vec2 edge = smoothstep(vec2(0.5), vec2(0.495), abs(bent));
    gl_FragColor = vec4(clamp(color, 0.0, 1.0) * edge.x * edge.y, 1.0);
}
