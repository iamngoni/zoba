/**
 * Drafting
 * A fine grid with stronger lines every few cells, which can fade away from a point. For
 * technical sheets, maps and instruments.
 * @for texture
 */
precision highp float;

uniform vec2 u_resolution;
uniform vec3 ground;    // @color @default #0D2F6B @label The sheet
uniform vec3 line;      // @color @default #8FB4FF @label The lines
uniform float cell;     // @range 6, 120 @default 20 @label How wide a cell is
uniform float each;     // @range 1, 12 @default 5 @label How many cells to a stronger line
uniform float strength; // @range 0, 1 @default 0.45 @label How clear the lines are
uniform float fade;     // @range 0, 1 @default 0 @label How much they fade towards the edges
uniform float focus_x;  // @range 0, 1 @default 0.5 @label Where they stay, from the left
uniform float focus_y;  // @range 0, 1 @default 0.5 @label Where they stay, from below
uniform bool dots;      // @default false @label Dots where the lines would cross

// 1 on a line of one unit and nothing beside it.
float on(float at, float gap) {
    return 1.0 - smoothstep(0.4, 1.0, abs(mod(at + gap * 0.5, gap) - gap * 0.5));
}

void main() {
    // Lines begin at the top left, where people begin to count.
    vec2 at = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    vec2 fine = vec2(on(at.x, cell), on(at.y, cell));
    vec2 strong = vec2(on(at.x, cell * each), on(at.y, cell * each));
    float lines = max(max(fine.x, fine.y) * 0.4, max(strong.x, strong.y));
    if (dots) {
        vec2 near = abs(mod(at + cell * 0.5, cell) - cell * 0.5);
        lines = 1.0 - smoothstep(0.8, 1.5, length(near));
    }
    vec2 from = (gl_FragCoord.xy / u_resolution - vec2(focus_x, focus_y)) * vec2(u_resolution.x / u_resolution.y, 1.0);
    float keep = mix(1.0, smoothstep(0.85, 0.1, length(from)), fade);
    gl_FragColor = vec4(mix(ground, line, lines * strength * keep), 1.0);
}
