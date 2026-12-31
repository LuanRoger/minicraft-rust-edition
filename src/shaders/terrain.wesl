import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::shaders::lighting::gust::plant_pixel;
import package::shaders::lighting::{ground_normal, light_texel, local_emission, lantern_frame, WIND, SOIL, AIR, CONTACT, ENVIRONMENT, gi_preview};
import package::shaders::lighting::clouds::value_noise;
import package::shaders::environments::{atmosphere, convection, lava};
import package::shaders::lighting::soil::shade_soil;
import package::shaders::lighting::mist::mist;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var relief: texture_2d_array<f32>;

fn slope_at(q: vec2<u32>) -> vec2<f32> {
    let v = textureLoad(tiles, q, 0).g;
    return (vec2<f32>(f32(v & 255u), f32(v >> 8u)) - 128.0) / 255.0;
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

fn ground_art(source: vec3<f32>, layer: u32, p: vec2<u32>, code: u32) -> vec3<f32> {
    var art = source;
    // Grass interior quadrants 13..16. Both source shades are decoded sRGB.
    if layer >= 13u && layer < 17u && light_texel(AIR).w > 0.0 {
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
    let piece = vec2(8u);
    let pos = min(vec2<u32>(input.uv * vec2<f32>(grid * piece)), grid * piece - 1u);
    let q = pos / piece;
    let cell = vec2<u32>(q.x, grid.y - 1u - q.y);
    let tile = textureLoad(tiles, cell, 0);
    if (tile.a & 1u) == 0u { discard; }
    // The elevation inspector keeps the original packed grayscale tint.
    if (tile.b >> 8u) == 255u { return vec4<f32>(vec3<f32>(f32(tile.g & 255u) / 255.0), 1.0); }
    var pixel = pos % piece;
    var flags = tile.a;
    var layer = tile.r & 511u;
    let overlay = tile.r >> 9u;
    var albedo = vec4(0.);
    if overlay != 0u {
        albedo = textureLoad(atlas, pixel + vec2(0u,8u), overlay + 40u, 0);
        if albedo.a > 0. {
            layer = 296u + overlay;
            flags &= ~14u;
        }
    }
    if (flags & 8u) != 0u { pixel.x = piece.x - 1u - pixel.x; }
    if (flags & 4u) != 0u { pixel.y = piece.y - 1u - pixel.y; }
    if (flags & 2u) != 0u { pixel = pixel.yx; }
    let world = floor(input.world_position.xy) + 0.5;
    let contact = light_texel(CONTACT);
    let plant = tile.r >= 73u && (tile.r < 85u || (tile.r < 97u && contact.w > 0.0 && distance(world, contact.xy) < 36.0));
    if plant {
        let sample = plant_pixel(tile.r, pixel, world, light_texel(WIND), contact);
        pixel = sample.xy;
        layer = sample.z;
    }
    pixel.y += (layer >> 8u) * 8u;
    let material = textureLoad(relief, pixel, layer & 255u, 0);
    // Plant layers include baked grass. Move only the foreground pixels.
    if plant && material.a == 0.0 {
        pixel = pos % piece;
        layer = 13u + (tile.r - 73u) % 4u;
    }
    if albedo.a == 0. {
        albedo = textureLoad(atlas, pixel, layer & 255u, 0);
    }
    let env = light_texel(ENVIRONMENT);
    if (layer >= 191u && layer < 195u) || (layer >= 199u && layer < 208u && albedo.a == 0.0) {
        // Extrude the authored southern silhouette into its cutout and the
        // next tile. The three neighbor bits work even on the last chunk row.
        let under = layer < 195u && (tile.b & 1u) != 0u;
        if under || (layer >= 205u && layer <= 207u) {
            let right = (pos.x / 8u) & 1u;
            let joined = (tile.b & (2u << right)) != 0u;
            let border = select(layer, select(205u + 2u * right, 206u, joined), under);
            let depth = select(i32(pixel.y) - 8, i32(pos.y % 16u), under);
            let offset = 5 + i32(3. * value_noise((world + light_texel(SOIL).zw) / 32.));
            let row = max(0, 8 + depth - offset);
            if row < 8 && textureLoad(atlas,vec2(i32(pixel.x),row),border,0).a > 0. {
                let shade = light_texel(0).rgb * vec3(0.50,0.63,0.84) + light_texel(11).rgb * 0.18;
                return vec4(shade * select(1.,0.66,row > 4),1.);
            }
        }
        return vec4(atmosphere(world), 1.0);
    }
    // Thin whole cloud motifs, including their midtones and shadows.
    if layer >= 195u && layer < 199u && (tile.b >> 8u) < 169u {
        albedo = vec4(0.54,0.54,0.54,1.0);
    }
    let f = fract(world / 16.0);
    let heat = vec4<f32>((vec4(tile.b) >> vec4(0u,2u,4u,6u)) & vec4(3u)) / 3.0;
    let sides = mix(heat.xz,heat.yw,f.x);
    let glow = mix(sides.x,sides.y,f.y);
    let rock_position = (world + light_texel(SOIL).zw) / 32.0;
    if layer >= 212u && layer < 253u && albedo.a > 0.0 && !gi_preview() {
        let frame = (u32(env.z * 6.0) + (tile.b >> 8u)) % 8u;
        let q = (pos.x / 8u % 2u) + 2u * (pos.y / 8u % 2u);
        let molten = textureLoad(atlas, pixel, 212u + frame * 4u + q, 0).rgb;
        if env.w == 4.0 {
            return vec4(lava(rock_position,env.z,glow,molten), 1.);
        }
        let p = floor((world + light_texel(SOIL).zw) / 2.0) / 16.0;
        let flow = 0.72 * value_noise(p + vec2(env.z * 0.13, -env.z * 0.17))
            + 0.28 * value_noise(p * 4.0 - vec2(env.z * 0.26,env.z * 0.33));
        let heat = floor(flow * 6.0) / 6.0;
        return vec4(molten * vec3(1.35 + heat, 0.53, 0.4)
            + vec3(1.15, 0.49, 0.014) * heat * heat + vec3(1.9,0.79,0.14) * step(0.2, molten.g), 1.0);
    }
    if contact.w == 1.0 && contact.z > 1.0 && material.a > 0.0 && distance(world, contact.xy) < 8.0 {
        albedo = vec4(mix(albedo.rgb, vec3(1.0, 0.86, 0.55), 0.38), albedo.a);
    }
    // Plant layers start at 73; leave their baked outlines and flowers intact.
    if layer < 73u && !plant && env.w == 1.0 {
        let code = select(tile.b & ~15u, tile.b, light_texel(AIR).w > 0.0);
        albedo = vec4(ground_art(albedo.rgb, layer, pos % 16u, code), albedo.a);
    }
    // Only interpolate relief. Atlas coordinates and edges stay on the pixel grid.
    let sw = cell & vec2(~1u);
    let south = mix(slope_at(sw), slope_at(sw + vec2(1u,0u)), f.x);
    let north = mix(slope_at(sw + vec2(0u,1u)), slope_at(sw + vec2(1u)), f.x);
    let slope = mix(south, north, f.y);
    let height = round(material.a * 255.0);
    let options = light_texel(8);
    var normal = ground_normal(slope);
    if height > 0.0 {
        normal = sprite_normal(material.rgb, flags, options.x);
        if layer < 51u {
            normal = normalize(normal + vec3(ground_normal(slope).xy, 0.0));
        }
    }
    if options.y == 1.0 { return albedo; }
    if options.y == 2.0 { return vec4<f32>(normal * 0.5 + 0.5, albedo.a); }
    if options.y == 3.0 { return vec4<f32>(vec3<f32>(height / 44.0), albedo.a); }
    let receiver = vec3<f32>(world, height);
    let sand = (layer >= 26u && layer < 34u) || (layer >= 97u && layer < 101u)
        || (layer >= 60u && layer < 64u && material.b > 0.5);
    var id = select(4u, 3u, sand);
    if height > 0.0 {
        id = select(select(5u, 7u, layer >= 97u), 6u, layer < 51u);
    }
    // Stairs, ruins and chests keep their original neutral material.
    if layer >= 135u { id = 0u; }
    var color = shade_soil(albedo.rgb, normal, receiver, local_emission(world), id, tile.a);
    let corners = vec4<f32>((vec4(tile.a) >> vec4(8u,10u,12u,14u)) & vec4(3u)) / 3.0;
    let edges = mix(corners.xz,corners.yw,f.x);
    let cover = mix(edges.x,edges.y,f.y);
    if env.w >= 2.0 && !gi_preview() && light_texel(10).w == 0.0 && light_texel(9).w == 0.0 {
        let strata = value_noise(rock_position);
        color *= 0.75 + 0.48 * strata;
        if layer >= 34u && layer < 51u {
            let cold = select(vec3(0.56,0.56,0.68),vec3(0.48,0.55,0.48),env.w == 3.0);
            let hot = select(vec3(0.46,0.32,0.33),vec3(0.41,0.28,0.51),env.w == 5.0);
            color *= select(cold,hot,env.w >= 4.0) * (1.35 - cover * 0.68);
        } else if layer >= 155u && layer < 179u {
            color += albedo.rgb * select(0.31, 0.62, layer >= 175u);
        } else if layer >= 179u && layer < 191u {
            color *= 1.35 * (1.0 - 0.83 * cover);
        } else if (layer >= 135u && layer < 139u) || (layer >= 151u && layer < 155u) {
            color += albedo.rgb * 0.56;
        }
        var radiance = vec3(0.65,0.105,0.009);
        if env.w == 4.0 && glow > 0. {
            let warmth = convection(rock_position,env.z).z;
            radiance = mix(vec3(0.46,0.041,0.006),vec3(1.37,0.29,0.018),warmth);
        }
        color += radiance * glow * (0.46 + strata) * (albedo.rgb + 0.19);
    }
    if env.w == 0.0 {
        color *= vec3(0.8,0.96,1.16);
        if layer >= 195u && layer < 212u && !gi_preview() {
            color += albedo.rgb * light_texel(10).rgb * vec3(0.28,0.21,0.18);
        }
        if layer >= 171u && layer < 175u { color += albedo.rgb * vec3(0.05,0.18,0.32); }
    }
    if options.y == 0.0 && light_texel(10).w == 0.0 && light_texel(9).w == 0.0 && light_texel(6).w == 0.0 && !gi_preview() {
        // Animate only the flame pixels, leaving the occlusion and GI field stable.
        if layer >= 376u && layer < 380u && height > 0. && albedo.r > 0.75 {
            let tick = floor(env.z * 9.);
            let pulse = 0.85 + 0.3 * sin(tick * 2.7 + floor(world.x / 16.));
            color += albedo.rgb * pulse;
        }
        color = lantern_frame(world, color);
    }
    return vec4<f32>(mist(color, receiver, cover), albedo.a);
}
