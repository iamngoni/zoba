/**
 * Reeded
 * A photograph behind a pane of reeded glass: still there, but nobody can be recognised.
 * @for photo
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content
uniform float rib;         // @range 6, 160 @default 32 @label How wide a rib is
uniform float bend;        // @range 0, 1 @default 0.6 @label How strongly it bends the light
uniform float split;       // @range 0, 1 @default 0.3 @label How much the colours part
uniform float shade;       // @range 0, 1 @default 0.4 @label How clear the ribs are
uniform bool lying;        // @default false @label The ribs lie down

vec3 seen(vec2 at) {
    vec4 own = texture2D(picture, clamp(at / u_resolution, 0.002, 0.998));
    // Past a round corner there is nothing, so what is here has to do.
    if (own.a < 0.5) own = texture2D(picture, gl_FragCoord.xy / u_resolution);
    return own.rgb / max(own.a, 0.001);
}

void main() {
    vec2 way = lying ? vec2(0.0, 1.0) : vec2(1.0, 0.0);
    float at = dot(gl_FragCoord.xy, way) / rib;
    float across = fract(at) - 0.5;
    // A rib is a lens: it shows a wide strip of what is behind it.
    float shift = (across * 2.6 + 3.2 * across * across * across) * rib * bend * 2.2;
    float part = split * rib * 0.16;
    vec3 color;
    color.r = seen(gl_FragCoord.xy + way * (shift + part)).r;
    color.g = seen(gl_FragCoord.xy + way * shift).g;
    color.b = seen(gl_FragCoord.xy + way * (shift - part)).b;
    color *= 1.0 - shade * 0.55 * smoothstep(0.32, 0.5, abs(across));
    color += shade * 0.16 * smoothstep(0.16, 0.0, abs(across + 0.24));
    float alpha = texture2D(picture, gl_FragCoord.xy / u_resolution).a;
    gl_FragColor = vec4(clamp(color, 0.0, 1.0) * alpha, alpha);
}
