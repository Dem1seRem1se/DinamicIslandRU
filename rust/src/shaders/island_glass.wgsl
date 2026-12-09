// Dynamic Island RU — Liquid Glass base shader.
// Rounded glass body, layered gradients, rim light and soft outer glow.

struct GlassParams {
    resolution: vec2<f32>,
    time: f32,
    opacity: f32,
    radius: f32,
    glow: f32,
    accent: vec4<f32>,
    tint: vec4<f32>,
};
struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};
@group(0) @binding(0) var<uniform> params: GlassParams;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0)
    );
    let p = positions[vertex_index];
    var out: VertexOut;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.uv = p * 0.5 + vec2<f32>(0.5);
    return out;
}
fn rounded_box_distance(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}
@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let centered = in.uv * 2.0 - vec2<f32>(1.0);
    let aspect = params.resolution.x / max(params.resolution.y, 1.0);
    let p = vec2<f32>(centered.x * aspect, centered.y);
    // The capsule fills the whole window (1 px inset for anti-aliasing). The window is transparent
    // around it; the fallback window region uses the same radius.
    let px = 2.0 / max(params.resolution.y, 1.0);
    let half_size = vec2<f32>(max(aspect - px, 0.01), max(1.0 - px, 0.01));
    let d = rounded_box_distance(p, half_size, clamp(params.radius, 0.02, 0.9));
    let aa = max(fwidth(d), 0.001);
    let body = 1.0 - smoothstep(-aa, aa, d);
    let edge = 1.0 - smoothstep(0.0, 0.035, abs(d));
    let outer_glow = exp(-max(d, 0.0) * 18.0) * params.glow;
    let vertical = 1.0 - in.uv.y;
    let breathing = 0.5 + 0.5 * sin(params.time * 0.85);
    let top_light = pow(max(vertical, 0.0), 2.4) * (0.075 + breathing * 0.025);
    let lower_tint = (1.0 - vertical) * 0.12;
    let shimmer = 0.018 * sin((in.uv.x * 8.0 + params.time * 0.18) * 6.28318);
    let base = params.tint.rgb + params.accent.rgb * (top_light + lower_tint + shimmer);
    let glass = base + vec3<f32>(0.025 + top_light);
    let rim = params.accent.rgb * edge * 0.65;
    let color = glass * body + rim + params.accent.rgb * outer_glow * 0.22;
    // Opacity controls every pixel, including the outer glow; zero means fully transparent.
    let alpha = clamp((body + outer_glow * 0.16) * params.opacity, 0.0, 1.0);
    return vec4<f32>(color, alpha);
}
