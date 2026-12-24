/**
 * Neon
 * A glowing tube that follows the edge from the inside. The rest is dark glass that catches
 * its light.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #FF3D81 @label The light
uniform vec3 dark;       // @color @default #1A0E1C @label The dark glass
uniform float tube;      // @range 1, 30 @default 5 @label How thick the tube is
uniform float gap;       // @range 0, 40 @default 5 @label How far it is from the edge
uniform float glow;      // @range 0, 2 @default 1 @label How much it glows

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    float from = abs(inside().r - gap - tube * 0.5);
    float on = 1.0 - smoothstep(tube * 0.5 - 0.6, tube * 0.5 + 0.6, from);
    float heart = 1.0 - smoothstep(0.0, tube * 0.42, from);
    float halo = exp(-max(from - tube * 0.4, 0.0) / (tube * 2.2));
    vec3 own = blend(dark, color, clamp(halo * glow * 0.8, 0.0, 1.0));
    vec3 light = blend(color, vec3(1.0, 0.97, 0.95), heart * 0.92 + 0.12);
    gl_FragColor = vec4(mix(own, light, on), 1.0);
}
