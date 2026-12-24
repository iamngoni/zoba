/**
 * Ribs
 * A pane of ribbed glass in front of what is behind it: shapes and colours come through, but
 * nothing can be read.
 * @for glass
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D backdrop; // @backdrop
uniform sampler2D shape;    // @sdf
uniform float rib;          // @range 4, 80 @default 16 @label How wide a rib is
uniform float bend;         // @range 0, 2 @default 1 @label How strongly it bends the light
uniform vec3 tint;          // @color @default #FFFFFF @label The colour of the glass
uniform float amount;       // @range 0, 1 @default 0.12 @label How strong its colour is
uniform float shade;        // @range 0, 1 @default 0.45 @label How clear the ribs are
uniform bool lying;         // @default false @label The ribs lie down

vec3 behind(vec2 at) {
    vec4 own = texture2D(backdrop, clamp(at / u_resolution, 0.0, 1.0));
    return own.rgb / max(own.a, 0.001);
}

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

void main() {
    vec2 way = lying ? vec2(0.0, 1.0) : vec2(1.0, 0.0);
    float across = fract(dot(gl_FragCoord.xy, way) / rib) - 0.5;
    float shift = (across * 3.0 + across * across * across * 9.0) * rib * bend;
    vec3 color = vec3(0.0);
    // Glass like this isn't quite clear either.
    for (int i = 0; i < 5; i++) {
        float n = float(i) - 2.0;
        vec3 there = behind(gl_FragCoord.xy + way * (shift + n * rib * 0.09) + way.yx * n * 0.9);
        color += there * there;
    }
    color = mix(sqrt(color / 5.0), tint, amount);
    color *= 1.0 - shade * 0.5 * smoothstep(0.3, 0.5, abs(across));
    color += shade * 0.2 * smoothstep(0.13, 0.0, abs(across + 0.22));
    color += 0.3 * (1.0 - smoothstep(0.5, 1.7, inside().r));
    gl_FragColor = vec4(clamp(color, 0.0, 1.0), 1.0);
}
