import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, functions::get_tag};
import package::shaders::lighting::{shade_with_visibility, light_texel};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let frame = get_tag(input.instance_index);
    let actor = (frame >> 6u) & 63u;
    let row = select((frame >> 2u) & 3u, actor + 2u, actor != 0u);
    let origin = vec2<u32>(frame & 3u, row) * 16u;
    let pixel = vec2<u32>(input.uv * 16.0);
    let swimming = actor != 0u && (frame & 4u) != 0u;
    if swimming && pixel.y >= 11u { discard; }
    let x = select(pixel.x, 15u - pixel.x, (frame & 16u) != 0u);
    var art = textureLoad(sheet, origin + vec2(x, pixel.y), 0);
    if art.a < 0.5 { discard; }
    // Recolor only Paul's shirt pixels; keep the outline, skin and walk masks.
    let tier = frame >> 12u;
    if actor == 0u && row == 0u && tier > 0u && pixel.y >= 9u && pixel.y <= 12u
        && art.b == 0.0 && art.g > 0.0 {
        let mail = array(vec3(0.39,0.16,0.05), vec3(0.46,0.57,0.68),
            vec3(0.10,0.43,0.22), vec3(0.11,0.54,0.73));
        art = vec4(mail[tier - 1u] * select(0.72,1.3,pixel.y == 9u), 1.0);
    }
    let world = floor(input.world_position.xy) + 0.5;
    let body = max(0.0, select(14.0, 8.0, row == 1u || row == 2u || swimming) - f32(pixel.y));
    let height = select(body, f32(frame >> 12u), actor != 0u && (frame & 8u) != 0u);
    let p = (vec2<f32>(pixel) - vec2(7.5, 6.0)) * vec2(0.14, -0.12);
    let normal = normalize(vec3(p * light_texel(8).x, 1.0));
    let view = light_texel(8).y;
    if view == 1.0 { return art; }
    if view == 2.0 { return vec4(normal * 0.5 + 0.5, 1.0); }
    if view == 3.0 { return vec4(vec3(height / 44.0), 1.0); }
    if view >= 5.0 { discard; }
    let lit = shade_with_visibility(art.rgb, normal, vec3(world, height), 8u, vec3(0.0),
        smoothstep(0.0, 8.0, height));
    return vec4(select(lit, mix(lit, vec3(1.0, 0.1, 0.06), 0.78), (frame & 32u) != 0u), 1.0);
}
