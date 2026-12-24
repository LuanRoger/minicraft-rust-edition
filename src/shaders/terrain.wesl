import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::shaders::lighting::{ground_normal, light_texel, shade_receiver, local_emission};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var relief: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(10) var particle_lights: texture_2d<f32>;

fn firefly_irradiance(receiver: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let size = textureDimensions(particle_lights);
    // The material's fallback image is 1×1; it has no contributing lights.
    if size.y != 2u { return vec3(0.0); }
    var energy = 0.0;
    for (var lane = 0i; lane < i32(size.x); lane++) {
        let source = textureLoad(particle_lights, vec2(lane, 0), 0);
        let delta = source.xyz - receiver;
        let d2 = dot(delta, delta);
        if source.w > 0.0 && d2 < 400.0 {
            let attenuation = 1.0 - d2 / 400.0;
            let facing = max(dot(normal, delta) * inverseSqrt(max(0.01, d2)), 0.0);
            energy += source.w * attenuation * attenuation * facing;
        }
    }
    return vec3(0.43, 0.82, 1.0) * min(energy, 0.45);
}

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
    let material = textureLoad(relief, pixel, tile.r, 0);
    let height = round(material.a * 255.0);
    let options = light_texel(8);
    var normal = ground_normal(slope);
    if height > 0.0 { normal = sprite_normal(material.rgb, tile.a, options.x); }
    if options.y == 1.0 { return albedo; }
    if options.y == 2.0 { return vec4<f32>(normal * 0.5 + 0.5, albedo.a); }
    if options.y == 3.0 { return vec4<f32>(vec3<f32>(height / 44.0), albedo.a); }
    let receiver = vec3<f32>(world, height);
    let color = shade_receiver(albedo.rgb, normal, receiver,
        firefly_irradiance(receiver, normal), local_emission(world));
    return vec4<f32>(color, albedo.a);
}
