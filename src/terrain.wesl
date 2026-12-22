import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::lighting::shade_diffuse;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tiles: texture_2d<u32>;

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let grid = textureDimensions(tiles);
    let piece = textureDimensions(atlas);
    let pos = min(vec2<u32>(input.uv * vec2<f32>(grid * piece)), grid * piece - 1u);
    let q = pos / piece;
    let tile = textureLoad(tiles, vec2<u32>(q.x, grid.y - 1u - q.y), 0);
    if (tile.a & 1u) == 0u { discard; }
    // The elevation inspector keeps the original packed grayscale tint.
    if tile.b >= 256u { return vec4<f32>(vec3<f32>(f32(tile.g & 255u) / 255.0), 1.0); }
    var pixel = pos % piece;
    if (tile.a & 8u) != 0u { pixel.x = piece.x - 1u - pixel.x; }
    if (tile.a & 4u) != 0u { pixel.y = piece.y - 1u - pixel.y; }
    if (tile.a & 2u) != 0u { pixel = pixel.yx; }
    let albedo = textureLoad(atlas, pixel, tile.r, 0);
    let slope = (vec2<f32>(f32(tile.g & 255u), f32(tile.g >> 8u)) - 128.0) / 255.0;
    let world = floor(input.world_position.xy) + 0.5;
    return vec4<f32>(shade_diffuse(albedo.rgb, slope, world), albedo.a);
}
