/**
 * Horizon
 * The edge of a planet with its thin air, the sun just behind it. For something vast:
 * science, climate, travel, a launch.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 space;   // @color @default #050812 @label The dark
uniform vec3 air;     // @color @default #4E9BFF @label The air
uniform vec3 sun;     // @color @default #FFF0D2 @label The sun
uniform float height; // @range 0, 1 @default 0.35 @label How high the edge is
uniform float curve;  // @range 0.1, 2 @default 0.7 @label How small the planet is
uniform float side;   // @range 0, 1 @default 0.5 @label Where the sun is
uniform float haze;   // @range 0.2, 3 @default 1 @label How thick the air is
uniform float stars;  // @range 0, 1 @default 0.4 @label Stars

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

void main() {
    // In widths of the layer.
    vec2 at = gl_FragCoord.xy / u_resolution.x;
    float radius = 1.4 / curve;
    vec2 middle = vec2(0.5, height * u_resolution.y / u_resolution.x - radius);
    float far = length(at - middle) - radius;
    float near = exp(-pow((at.x - side) * 2.4, 2.0));
    vec3 color = space;
    if (far > 0.0) {
        float glow = exp(-far * 16.0 / haze);
        float speck = step(0.9975, chance(floor(gl_FragCoord.xy / 1.5))) * chance(floor(gl_FragCoord.xy / 1.5) + 9.0);
        color += stars * speck * (1.0 - glow);
        color += air * glow * (0.18 + 0.95 * near);
        color += sun * pow(glow, 6.0) * near * 0.9;
        color += sun * exp(-far * 300.0) * (0.25 + near);
    } else {
        color *= 0.6;
        color += air * exp(far * 46.0 / haze) * (0.12 + 0.5 * near);
        color += sun * exp(far * 420.0) * (0.25 + near);
    }
    gl_FragColor = vec4(grainy(color, 0.12), 1.0);
}
