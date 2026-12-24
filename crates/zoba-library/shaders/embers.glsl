/**
 * Embers
 * Drops that glow, melt together and part. Warm and slow, on a dark ground.
 * @for ground
 */
precision highp float;

uniform vec2 u_resolution;
uniform float u_time;
uniform vec3 night;   // @color @default #140807 @label The dark
uniform vec3 color;   // @color @default #FF4A1C @label What glows
uniform vec3 hot;     // @color @default #FFE2B0 @label Where it is hottest
uniform float size;   // @range 0.3, 2.5 @default 1 @label How large the drops are
uniform float glow;   // @range 0, 1 @default 0.6 @label How far they shine
uniform float seed;   // @range 0, 50 @default 3 @label Another arrangement
uniform float speed;  // @range 0, 3 @default 1 @label How fast they move
uniform float grain;  // @range 0, 1 @default 0.3 @label Grain

// The same number from 0 to 1 for the same place, and no pattern in it.
float chance(vec2 at) {
    vec2 own = fract(at * vec2(0.7548777, 0.5698403));
    own += dot(own, own.yx + vec2(27.31, 41.77));
    return fract((own.x * 7.13 + 1.7) * (own.y * 5.71 + 3.3));
}

// Mixes light rather than numbers, so that the middle isn't muddy.
vec3 blend(vec3 from, vec3 to, float part) {
    return sqrt(mix(from * from, to * to, clamp(part, 0.0, 1.0)));
}

vec3 grainy(vec3 color, float amount) {
    return clamp(color + (chance(floor(gl_FragCoord.xy) + 0.5) - 0.5) * 0.18 * amount, 0.0, 1.0);
}

void main() {
    float least = min(u_resolution.x, u_resolution.y);
    vec2 at = gl_FragCoord.xy / least;
    vec2 room = u_resolution / least;
    float time = u_time * 0.12 * speed;
    float heat = 0.0;
    for (int i = 0; i < 8; i++) {
        float n = float(i) + seed * 1.37;
        vec2 way = vec2(sin(n * 2.399 + time * (0.6 + 0.09 * float(i))), cos(n * 3.771 - time * (0.5 + 0.07 * float(i))));
        vec2 from = at - room * (0.5 + 0.34 * way * sqrt(fract(n * 0.7549)));
        float radius = size * (0.1 + 0.11 * fract(n * 0.618));
        // Nothing past twice its radius, so that they only pull at those beside them.
        float near = max(0.0, 1.0 - dot(from, from) / (4.0 * radius * radius));
        heat += near * near * near;
    }
    float drop = smoothstep(0.4, 0.44, heat);
    vec3 own = blend(night, color, pow(clamp(heat / 0.42, 0.0, 1.0), 0.8) * glow * 0.45);
    // The edge glows darker than the middle, as on glass that melts.
    vec3 inner = blend(color * 0.62, color, smoothstep(0.42, 0.6, heat));
    inner = blend(inner, hot, smoothstep(0.55, 1.35, heat));
    gl_FragColor = vec4(grainy(mix(own, inner, drop), grain), 1.0);
}
