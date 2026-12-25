import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::shaders::lighting::{ground_normal, light_texel, shade_receiver, local_emission};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var relief: texture_2d_array<f32>;

fn sprite_normal(encoded: vec3<f32>, flags: u32, strength: f32) -> vec3<f32> {
    var n = encoded * 2.0 - 1.0;
    // UNORM8 cannot represent 0.5 exactly. Restore authored flat axes.
    n = select(n, vec3<f32>(0.0), abs(n) < vec3<f32>(0.004));
    // Undo the UV transform in reverse order. Sheet Y points down,
    // so a diagonal swap in texture space exchanges and negates X/Y.
    if (flags & 2u) != 0u { n = vec3<f32>(-n.y, -n.x, n.z); }
    if (flags & 4u) != 0u { n.y = -n.y; }
    if (flags & 8u) != 0u { n.x = -n.x; }
    return normalize(mix(vec3<f32>(0.0, 0.0, 1.0), normalize(n), strength));
}

fn ground_art(source: vec3<f32>, layer: u32, p: vec2<u32>, code: u32) -> vec3<f32> {
    var art = source;
    // Grass interior quadrants 13..16. Both source shades are decoded sRGB.
    if layer >= 13u && layer < 17u {
        let density = (code >> 2u) & 3u;
        let spot = (p.x * 3u + p.y * 5u) % 7u;
        if source.r > 0.2 && spot >= array<u32,4>(1u, 3u, 5u, 7u)[density] {
            art = vec3(0.11697, 0.37626, 0.11697);
        }
        if density == 3u && ((p.x == 7u && p.y == 5u) || (p.x == 9u && p.y == 10u)) {
            art = vec3(0.2705, 0.6514, 0.2705);
        }
    }
    let tone = code & 3u;
    // Warm dry ground, cooler moist ground. Keep each linear channel within 5%.
    let luma = dot(art, vec3(0.2126, 0.7152, 0.0722));
    let chroma = art - vec3(luma);
    if tone == 1u { art = clamp(art * vec3(1.05, 1.025, 0.95) - chroma * 0.015, art * 0.95, art * 1.05); }
    if tone == 2u { art = clamp(art * vec3(0.95, 0.96, 1.04) + chroma * 0.015, art * 0.95, art * 1.05); }
    let id = (code >> 4u) & 15u;
    if id == 0u || f32(code >> 8u) >= light_texel(8).z { return art; }
    let kind = (id - 1u) / 3u;
    let center = array<vec2<i32>,3>(vec2(4, 6), vec2(10, 10), vec2(8, 5))[(id - 1u) % 3u];
    let uv = vec2<i32>(p) - center + vec2<i32>(3, 4);
    if all(uv >= vec2<i32>(0)) && all(uv < vec2<i32>(8)) {
        let detail = textureLoad(atlas, uv, 130u + kind, 0);
        return select(art, detail.rgb, detail.a > 0.5);
    }
    return art;
}

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let grid = textureDimensions(tiles);
    let piece = textureDimensions(atlas);
    let pos = min(vec2<u32>(input.uv * vec2<f32>(grid * piece)), grid * piece - 1u);
    let q = pos / piece;
    let tile = textureLoad(tiles, vec2<u32>(q.x, grid.y - 1u - q.y), 0);
    if (tile.a & 1u) == 0u { discard; }
    // The elevation inspector keeps the original packed grayscale tint.
    if (tile.b >> 8u) == 255u { return vec4<f32>(vec3<f32>(f32(tile.g & 255u) / 255.0), 1.0); }
    var pixel = pos % piece;
    if (tile.a & 8u) != 0u { pixel.x = piece.x - 1u - pixel.x; }
    if (tile.a & 4u) != 0u { pixel.y = piece.y - 1u - pixel.y; }
    if (tile.a & 2u) != 0u { pixel = pixel.yx; }
    var albedo = textureLoad(atlas, pixel, tile.r, 0);
    // Plant layers start at 73; leave their baked outlines and flowers intact.
    if tile.r < 73u {
        albedo = vec4(ground_art(albedo.rgb, tile.r, pos % 16u, tile.b), albedo.a);
    }
    let slope = (vec2<f32>(f32(tile.g & 255u), f32(tile.g >> 8u)) - 128.0) / 255.0;
    let world = floor(input.world_position.xy) + 0.5;
    let material = textureLoad(relief, pixel, tile.r, 0);
    let height = round(material.a * 255.0);
    let options = light_texel(8);
    var normal = ground_normal(slope);
    if height > 0.0 { normal = sprite_normal(material.rgb, tile.a, options.x); }
    if options.y == 1.0 { return albedo; }
    if options.y == 2.0 { return vec4<f32>(normal * 0.5 + 0.5, albedo.a); }
    if options.y == 3.0 { return vec4<f32>(vec3<f32>(height / 44.0), albedo.a); }
    let receiver = vec3<f32>(world, height);
    let color = shade_receiver(albedo.rgb, normal, receiver, vec3<f32>(0.0), local_emission(world));
    return vec4<f32>(color, albedo.a);
}
