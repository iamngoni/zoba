/**
 * Scanlines
 * The lines of an old monitor, with colours that are a little apart.
 * @for effect
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D picture; // @content

uniform float gap;         // @range 2, 16 @default 3 @label How far apart the lines are
uniform float strength;    // @range 0, 1 @default 0.35 @label How dark they are
uniform float split;       // @range 0, 12 @default 1.5 @label How far the colours are apart
uniform float glow;        // @range 0, 1 @default 0.3 @label How much bright things glow

vec4 seen(vec2 at) {
    return texture2D(picture, at / u_resolution);
}

void main() {
    vec2 at = gl_FragCoord.xy;
    vec4 own = seen(at);
    vec3 color = vec3(seen(at + vec2(split, 0.0)).r, own.g, seen(at - vec2(split, 0.0)).b);
    vec3 halo = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        float angle = float(i) * 2.3999632;
        halo += seen(at + vec2(cos(angle), sin(angle)) * (2.0 + float(i) * 0.9)).rgb;
    }
    halo /= 12.0;
    color += halo * halo * glow * 0.8;
    float line = 0.5 + 0.5 * cos(at.y / gap * 6.2831853);
    color *= 1.0 - strength * line;
    gl_FragColor = vec4(clamp(color, 0.0, 1.0) * own.a, own.a);
}
