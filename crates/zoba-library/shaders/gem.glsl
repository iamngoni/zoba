/**
 * Gem
 * A cut stone: flat faces that each catch the light in their own way.
 * @for material
 */
precision highp float;

uniform vec2 u_resolution;
uniform sampler2D shape; // @sdf

uniform vec3 color;      // @color @default #18B87A @label The stone
uniform float size;      // @range 8, 200 @default 46 @label How large a face is
uniform float bevel;     // @range 0, 60 @default 14 @label How wide the cut along the edge is
uniform float fire;      // @range 0, 1 @default 0.5 @label How much colour sparkles in it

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

// How far inside the shape a place is, and which way that grows.
vec3 inside() {
    return texture2D(shape, gl_FragCoord.xy / u_resolution).rgb;
}

// Which triangle of a net a place is in, and how far from its edge.
vec3 face(vec2 at) {
    vec2 leaning = vec2(at.x - at.y * 0.57735, at.y * 1.1547);
    vec2 cell = floor(leaning);
    vec2 part = leaning - cell;
    float other = step(1.0, part.x + part.y);
    vec3 own = other > 0.5 ? vec3(1.0 - part, part.x + part.y - 1.0) : vec3(part, 1.0 - part.x - part.y);
    return vec3(cell + other * 0.37, min(own.x, min(own.y, own.z)));
}

void main() {
    vec3 field = inside();
    vec2 at = gl_FragCoord.xy / size;
    vec3 near = face(at);
    vec3 deep = face(at * 1.63 + 7.7);
    float light = chance(near.xy) * 0.6 + chance(deep.xy + 3.0) * 0.4;
    // Faces near the edge follow it.
    float cut = 1.0 - smoothstep(bevel - 0.8, bevel + 0.8, field.r);
    float corner = floor(atan(field.b, field.g + 0.0001) / 0.7853982 + 0.5);
    float along = 0.5 - 0.5 * sin(corner * 0.7853982) + 0.25 * chance(vec2(corner, 5.0));
    light = mix(light, along, cut);
    vec3 own = blend(color * color * 0.35, color, smoothstep(0.0, 0.6, light));
    own = blend(own, vec3(1.0), 0.85 * smoothstep(0.72, 1.02, light));
    vec3 spark = 0.5 + 0.5 * cos(6.2831853 * (chance(near.xy + 9.0) + vec3(0.0, 0.33, 0.67)));
    own = mix(own, own * (0.55 + 0.9 * spark), fire * 0.75 * (1.0 - cut));
    float line = 1.0 - smoothstep(0.0, 1.3 / size, near.z);
    own += line * 0.22 * (1.0 - cut);
    own += 0.4 * (1.0 - smoothstep(0.4, 1.4, abs(field.r - bevel))) * step(0.5, bevel);
    gl_FragColor = vec4(clamp(own, 0.0, 1.0), 1.0);
}
