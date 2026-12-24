/**
 * Pressed
 * Pressed into the surface it stands on, like letters in thick paper: a shadow along the
 * upper edge and light along the lower one.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #DDD7CB @label The colour inside
uniform float depth;     // @range 1, 40 @default 6 @label How deep it is
uniform float shade;     // @range 0, 1 @default 0.6 @label How dark the shadow is
uniform float light;     // @range 0, 1 @default 0.6 @label How bright the lower edge is

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec3 field = inside();
    float near = exp(-max(field.r, 0.0) / (depth * 0.55));
    float up = -field.b * 0.85 + field.g * 0.4;
    vec3 own = color * (1.0 - shade * (0.62 * near * smoothstep(-0.25, 0.9, up) + 0.07));
    float lip = 1.0 - smoothstep(0.3, 1.6, field.r);
    own += light * lip * smoothstep(0.1, 0.9, -up) * 0.5;
    own *= 1.0 - shade * 0.25 * lip * smoothstep(0.0, 0.8, up);
    gl_FragColor = vec4(grainy(own, 0.2), 1.0);
}
