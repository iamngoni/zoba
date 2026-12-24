/**
 * Gel
 * Clear, coloured gel with a bright reflection on top and light that gathers below. For
 * buttons, big numbers and sweets.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #1E90FF @label The gel
uniform float round;     // @range 2, 80 @default 22 @label How round its edge is
uniform float gloss;     // @range 0, 1 @default 0.8 @label How bright the reflection is
uniform float depth;     // @range 0, 1 @default 0.6 @label How dark its edge is

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec3 field = inside();
    float from = clamp(field.r / round, 0.0, 1.0);
    float steep = 1.0 - from;
    float up = -field.b * steep;
    vec3 deep = color * color * 0.75;
    vec3 own = blend(deep, color, mix(1.0, 0.25 + 0.75 * from, depth));
    // Light that went in above comes out below.
    own = blend(own, mix(color, vec3(1.0), 0.55), 0.75 * smoothstep(0.1, 0.9, -up) * (1.0 - 0.4 * steep));
    float sheet = smoothstep(0.0, 0.5, up) * smoothstep(0.02, 0.22, from) * smoothstep(0.95, 0.35, from);
    float rim = 1.0 - smoothstep(0.5, 2.0, field.r);
    own += gloss * (sheet * 0.75 + rim * 0.16);
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
