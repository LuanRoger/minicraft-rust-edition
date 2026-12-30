struct Shape {
    pivot_height: vec4<f32>, // top-left UV pivot, height and reach
    footprint: vec4<f32>, // contact radii, contact strength and opacity
}
struct Params {
    sun: vec4<f32>,
    moon: vec4<f32>,
    origin_size: vec4<i32>,
    settings: vec4<f32>, // cell size, distance cap, edge softness
    options: vec4<f32>, // width, cutoff, proximity strength, diagnostic
    shapes: array<Shape,18>,
    wind: vec4<f32>,
    player: vec4<f32>,
    tool: vec4<i32>,
    scattering: u32,
}
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(3) var masks: texture_2d_array<f32>;

fn silhouette(uv: vec2<f32>, kind: u32) -> f32 {
    if any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return 0.0; }
    let pixel = vec2<i32>(floor(uv * 16.0));
    return step(params.options.y, textureLoad(masks, pixel + 4, kind, 0).r);
}
