/**
 * Grain
 * Fine film grain over everything. It takes the smoothness out of flat colours and gradients.
 * @for effect
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content

uniform float amount;      // @range 0, 1 @default 0.35 @label How strong it is
uniform float size;        // @range 1, 6 @default 1 @label How coarse it is
uniform bool colored;      // @default false @label Grains have colours

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

void main() {
    vec4 own = texture2D(picture, gl_FragCoord.xy / u_resolution);
    vec2 at = floor(gl_FragCoord.xy / size) + 0.5;
    // Two together are more often near the middle, like real grain.
    vec3 grain = vec3(chance(at) + chance(at + 31.0));
    if (colored) grain.gb = vec2(chance(at + 57.0) + chance(at + 93.0), chance(at + 121.0) + chance(at + 187.0));
    vec3 color = own.rgb / max(own.a, 0.001);
    // Least where it is all white or all black.
    float room = 0.45 + 1.1 * sqrt(max(dot(color, vec3(0.333)) * (1.0 - dot(color, vec3(0.333))), 0.0));
    color = clamp(color + (grain - 1.0) * 0.3 * amount * room, 0.0, 1.0);
    gl_FragColor = vec4(color * own.a, own.a);
}
