import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var field: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> sand: u32;

// Transparent pixels mark invalid refraction samples, including authored
// land cutouts inside a wet cell. Only the submerged bed writes this layer.
@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let grid = textureDimensions(tiles);
    let piece = textureDimensions(atlas);
    let uv = vec2<f32>(input.uv.x, 1.0 - input.uv.y);
    let q = min(vec2<u32>(uv * vec2<f32>(grid)), grid - 1u);
    if textureLoad(field, q / 2u + 1u, 0).r == 0.0 { discard; }
    let pixel = min(vec2<u32>(input.uv * vec2<f32>(grid * piece)), grid * piece - 1u) % piece;
    let layer = textureLoad(tiles, q, 0).r;
    if textureLoad(atlas, pixel, layer, 0).a == 0.0 { discard; }
    let bed = sand + q.x % 2u + 2u * (1u - q.y % 2u);
    return vec4<f32>(textureLoad(atlas, pixel, bed, 0).rgb, 1.0);
}
