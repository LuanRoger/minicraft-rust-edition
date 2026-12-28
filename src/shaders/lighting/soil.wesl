import package::shaders::lighting::{light_texel, AIR, SOIL, shade_receiver, object_visibility,
    directional_visibility, local_irradiance, gi_preview, shadow_view};
import package::shaders::lighting::clouds::{lattice_value, value_noise};

// Material numbers also identify particle impacts. Shore cutouts pass the
// material behind the border. An elevated sprite has no pool on its surface.
fn shade_soil(art: vec3<f32>, normal: vec3<f32>, receiver: vec3<f32>, emission: vec3<f32>,
        material: u32, flags: u32) -> vec3<f32> {
    let view = light_texel(8).y;
    if view == 8.0 { return vec3(0.0); }
    if view == 7.0 {
        return array(vec3(0.0), vec3(0.03,0.10,0.32), vec3(0.06,0.4,0.8),
            vec3(0.8,0.53,0.2), vec3(0.13,0.55,0.13), vec3(0.02,0.22,0.09),
            vec3(0.52), vec3(0.15,0.46,0.4))[material];
    }
    let settings = light_texel(SOIL);
    let zero = vec3<f32>(0.0);
    var pigment = art;
    if (material == 4u || material == 3u) && light_texel(AIR).w > 0.0 {
        let p = (receiver.xy + settings.zw) / 32.0;
        let variation = value_noise(p) + 0.35 * value_noise(p * 4.0) - 0.675;
        pigment *= 1.0 + variation * select(0.09, 0.23, material == 4u);
    }
    let elevated = receiver.z > 0.0 && material != 6u;
    if (max(settings.x, settings.y) == 0.0 && view != 5.0 && view != 6.0)
            || gi_preview() || shadow_view() != 0.0 || light_texel(6).w != 0.0 || light_texel(10).w != 0.0 {
        return shade_receiver(pigment, normal, receiver, material, emission);
    }
    let stone = material == 6u;
    let sand = material == 3u;
    let profile = select(select(4u, 8u, stone), 0u, sand) + ((flags >> 4u) & 3u);
    let soil = light_texel(SOIL + 1 + i32(profile));
    let tile = vec2<i32>(floor(receiver.xy / 16.0));
    let grain = lattice_value(vec2<i32>(floor(receiver.xy)) & vec2<i32>(1023));
    let fleck = lattice_value(vec2<i32>(floor(receiver.xy / 4.0)) & vec2<i32>(255));
    let wet = soil.x * (0.80 + 0.09 * grain + 0.11 * fleck) * settings.x;
    let capacity = (flags >> 6u) & 3u;
    var depth = -1.0;
    var glimmer = 0.0;
    if settings.y != 0.0 && capacity != 0u && soil[capacity] > 0.0 {
        // Skew and shift each depression. Smaller pools have room to form
        // farther off center; keep the water inside its eligible cell.
        let seed = lattice_value(tile & vec2<i32>(63));
        let size = sqrt(soil[capacity]);
        let shift = (vec2(seed, fract(seed * 7.0)) - 0.5) * (7.0 - 4.5 * size);
        let pos = receiver.xy - vec2<f32>(tile * 16) - 8.0 - shift;
        let axis = vec2(pos.x, pos.y + (fract(seed * 13.0) - 0.5) * pos.x * 0.7);
        let bed = value_noise(pos * vec2(0.21, 0.36) + seed * 64.0);
        depth = size * (3.5 + seed * 1.6) + (bed - 0.5) * 3.8 + (grain - 0.5) * 0.7
            - length(axis * vec2(0.81, 1.24 + fract(seed * 5.0) * 0.52));
        // A few horizontal pixels catch the sky at the far lip.
        glimmer = select(0.0, 0.24, axis.y > 0.0 && depth < 1.3 && fleck > 0.43);
    }
    if view == 5.0 { return vec3(wet); }
    if view == 6.0 { return vec3(select(0.0, 1.0, depth > 0.0)); }
    let darken = select(0.28, 0.38, sand);
    let base = pigment * (1.0 - wet * select(darken, 0.10, elevated));
    var color = shade_receiver(base, normal, receiver, material, zero);
    if depth > 0.0 || (stone && wet > 0.0) {
        let ray = reflect(normalize(vec3(0.0, 0.39, -1.0)), normal);
        let sky = mix(light_texel(10).rgb, light_texel(11).rgb, clamp(ray.z, 0.0, 1.0));
        let visibility = directional_visibility(receiver,
            select(object_visibility(receiver.xy, light_texel(9)).xy, vec2(1.0), receiver.z > 0.0));
        let sun = smoothstep(0.94, 0.997, dot(ray, light_texel(1).xyz)) * visibility.x;
        let moon = smoothstep(0.94, 0.997, dot(ray, light_texel(3).xyz)) * visibility.y;
        let sheen = sun * light_texel(2).rgb + moon * light_texel(4).rgb
            + local_irradiance(receiver, normal) * 0.46;
        if stone {
            color += wet * (0.15 + grain * 0.85) * (0.065 * sky + 0.17 * sheen);
        } else {
            color = mix(color * 0.55, sky, 0.34 + min(depth * 0.09, 0.28) + glimmer) + sheen * 0.21;
        }
    } else if depth > -0.9 {
        color *= 0.86;
    }
    return color + emission;
}
