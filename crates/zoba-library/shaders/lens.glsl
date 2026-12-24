/**
 * Lens
 * Clear, thick glass with a round edge that bends what is behind it. For bars, buttons and
 * players over pictures.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform sampler2D shape;    // @sdf
uniform float bevel;        // @range 2, 80 @default 24 @label How wide the round edge is
uniform float bend;         // @range 0, 2 @default 1 @label How strongly it bends the light
uniform float fringe;       // @range 0, 1 @default 0.35 @label How much the colours part
uniform float shine;        // @range 0, 1 @default 0.6 @label How much light it catches
uniform vec3 tint;          // @color @default #FFFFFF @label The colour of the glass
uniform float amount;       // @range 0, 1 @default 0.08 @label How strong its colour is

vec3 behind(vec2 at) {
    vec4 own = texture2D(backdrop, clamp(at / u_resolution, 0.0, 1.0));
    return own.rgb / max(own.a, 0.001);
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec3 field = inside();
    float steep = 1.0 - clamp(field.r / bevel, 0.0, 1.0);
    // The edge is a quarter of a circle, so light bends most where it is steepest.
    float height = sqrt(1.0 - steep * steep);
    vec2 push = field.gb * (1.0 - height) * bevel * bend * 3.2;
    vec3 color;
    color.r = behind(gl_FragCoord.xy + push * (1.0 + fringe * 0.22)).r;
    color.g = behind(gl_FragCoord.xy + push).g;
    color.b = behind(gl_FragCoord.xy + push * (1.0 - fringe * 0.22)).b;
    color = mix(color, tint, amount);
    vec3 way = vec3(-field.gb * steep, height);
    float glint = pow(max(dot(way, normalize(vec3(-0.5, 0.8, 0.45))), 0.0), 12.0);
    float under = pow(max(dot(way, normalize(vec3(0.5, -0.8, 0.45))), 0.0), 16.0);
    float rim = 1.0 - smoothstep(0.6, 1.8, field.r);
    color *= 1.0 - 0.16 * steep * steep;
    color += shine * (glint * 0.75 + under * 0.35 + rim * 0.28);
    gl_FragColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
