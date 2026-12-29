import package::shaders::lighting::clouds::{cloud_density, projected_cloud_density};

@group(constants::MATERIAL_BIND_GROUP) @binding(7) var lights: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var object_shadows: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var transport: texture_2d<f32>;

// Shared lighting functions (also compiled by the standalone particle pipeline).
// Checked by lighting::shader_matches_light_texture_layout.
const LOCAL_HEADER: i32 = 12;
const LOCAL_STRIDE: i32 = 11;
const GI_MAPPING: i32 = 101;
const WIND: i32 = 103;
const SOIL: i32 = 108;
const AIR: i32 = 121;
const WAKES: i32 = 123;
const CONTACT: i32 = 127;
const ENVIRONMENT: i32 = 128;
const SKY_PLANES: i32 = 129;

fn light_texel(index: i32) -> vec4<f32> {
    return textureLoad(lights, vec2<i32>(index, 0), 0);
}

fn gi_preview() -> bool {
    let mode = light_texel(GI_MAPPING).w;
    let options = light_texel(GI_MAPPING + 1);
    return mode == 1.0 || options.y != 0.0;
}

fn indirect_light(world: vec2<f32>) -> vec3<f32> {
    let mapping = light_texel(GI_MAPPING);
    if mapping.z == 0.0 { return vec3<f32>(0.0); }
    let q = vec2<i32>(floor((world - mapping.xy) / mapping.z));
    let size = vec2<i32>(textureDimensions(transport));
    if any(q < vec2<i32>(0)) || any(q >= size) { return vec3<f32>(0.0); }
    // Keep material and transport diagnostics unfiltered. The composed
    // bounce interpolates cell-centered lighting, not the pixel artwork.
    if gi_preview() { return textureLoad(transport, q, 0).rgb; }
    let position = (world - mapping.xy) / mapping.z - 0.5;
    let base = vec2<i32>(floor(position));
    let weight = fract(position);
    let lo = clamp(base, vec2<i32>(0), size - vec2<i32>(1));
    let hi = clamp(base + vec2<i32>(1), vec2<i32>(0), size - vec2<i32>(1));
    let bottom = mix(textureLoad(transport, lo, 0).rgb,
        textureLoad(transport, vec2<i32>(hi.x, lo.y), 0).rgb, weight.x);
    let top = mix(textureLoad(transport, vec2<i32>(lo.x, hi.y), 0).rgb,
        textureLoad(transport, hi, 0).rgb, weight.x);
    let energy = mix(bottom, top, weight.y);
    return min(energy * light_texel(GI_MAPPING + 1).x, vec3<f32>(1.0));
}

// Match lighting/local.rs: header, then position/radius, color/power,
// core/blocker count and eight optional cylindrical blockers per source.
fn local_base(i: i32) -> i32 { return LOCAL_HEADER + 1 + i * LOCAL_STRIDE; }

fn local_visibility(receiver: vec3<f32>, delta: vec3<f32>, base: i32) -> f32 {
    let count = i32(light_texel(base + 2).y);
    var shade = 0.0;
    for (var j = 0; j < count; j++) {
        let blocker = light_texel(base + 3 + j);
        let offset = blocker.xy - receiver.xy;
        let t = dot(offset, delta.xy) / max(dot(delta.xy, delta.xy), 0.001);
        // Avoid self-shadow on the receiving object or the emitter.
        if t <= 0.0 || t >= 1.0 || dot(offset, offset) <= blocker.z * blocker.z { continue; }
        let separation = offset - delta.xy * t;
        if receiver.z + delta.z*t < blocker.w {
            // Penumbra grows with receiver distance from the blocker.
            let width = 0.4 + 2.0*t;
            shade = max(shade, 1.0 - smoothstep(blocker.z - width, blocker.z + width, length(separation)));
        }
    }
    return 1.0 - shade * light_texel(base + 2).w;
}

fn local_irradiance(receiver: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let header = light_texel(LOCAL_HEADER);
    var sum = vec3<f32>(0.0);
    if header.z == 0.0 { return sum; }
    for (var i = 0; i < i32(header.x); i++) {
        let base = local_base(i);
        let source = light_texel(base);
        let delta = source.xyz - receiver;
        let d2 = dot(delta, delta);
        let falloff = 1.0 - d2 / (source.w * source.w);
        let facing = dot(delta, normal) * inverseSqrt(max(d2, 1.0));
        if falloff <= 0.0 || facing <= 0.0 { continue; }
        let visibility = local_visibility(receiver, delta, base);
        let power = light_texel(base + 1);
        sum += power.rgb * (power.w * facing * pow(falloff, header.w) * visibility);
    }
    return sum;
}

// Emission is separate from irradiance. Tiny lights have one sharp core;
// the lantern has a three-pixel wick inside a warm pane.
fn local_emission(world: vec2<f32>) -> vec3<f32> {
    let header = light_texel(LOCAL_HEADER);
    var emission = vec3<f32>(0.0);
    for (var i = 0; i < i32(header.x); i++) {
        let base = local_base(i);
        let pixel = floor(world) - floor(light_texel(base).xy);
        let radius = light_texel(base + 2).x;
        if radius <= 0.0 || any(abs(pixel) > vec2(radius+2.0)) { continue; }
        let power = header.y * light_texel(base + 1).rgb;
        if radius >= 2.0 {
            if abs(pixel.x) <= 1.0 && abs(pixel.y) <= 1.0 {
                emission += power * select(0.50, 1.45, pixel.x == 0.);
            }
        } else if all(pixel == vec2(0.)) {
            emission += power;
        }
    }
    return emission;
}

fn lantern_frame(world: vec2<f32>, scene: vec3<f32>) -> vec3<f32> {
    let header = light_texel(LOCAL_HEADER);
    for (var i = 0; i < i32(header.x); i++) {
        let base = local_base(i);
        let style = light_texel(base+2);
        if style.x < 2.0 { continue; }
        let p = floor(world) - floor(light_texel(base).xy);
        let x = abs(p.x);
        let rail = (x == 2. && abs(p.y) < 2.) || (x <= 2. && abs(p.y) == 2.);
        let cap = (x <= 1. && p.y == 3.) || (x == 0. && p.y == 4.);
        if rail || cap || (x == 0. && p.y < -2. && p.y >= -5.) || (x <= 1. && p.y == -6.) {
            let brass = select(vec3(0.032,0.013,0.009),vec3(0.42,0.17,0.047),p.y == 2. || p.y == -2.);
            return mix(scene, brass, style.z);
        }
    }
    return scene;
}

// Intersect small luminous spheres analytically, stopping at any hardware hit.
fn reflected_emitters(origin: vec3<f32>, ray: vec3<f32>, limit: f32) -> vec3<f32> {
    let header = light_texel(LOCAL_HEADER);
    var result = vec3<f32>(0.0);
    for (var i = 0; i < i32(header.x); i++) {
        let base = local_base(i);
        let offset = light_texel(base).xyz - origin;
        let t = dot(offset, ray);
        let radius = light_texel(base + 2).x;
        if t > 0.0 && t < limit && radius > 0.0 {
            let d = length(offset - t * ray);
            result += header.y * light_texel(base + 1).rgb * (1.0 - smoothstep(0.5*radius, radius, d));
        }
    }
    return result;
}

fn cloud_transmission(receiver: vec3<f32>, index: i32, strength: f32, plane: vec4<f32>, shape: vec4<f32>) -> f32 {
    if strength == 0.0 || all(light_texel(index + 1).rgb == vec3<f32>(0.0)) { return 1.0; }
    let density = projected_cloud_density(receiver, light_texel(index).xyz, plane, shape);
    // The slider specifies opacity through a full cloud. Interpolate optical depth.
    return exp(log(max(0.001, 1.0 - strength)) * density);
}

fn directional(normal: vec3<f32>, index: i32) -> vec3<f32> {
    var diffuse = max(0.0, dot(normal, light_texel(index).xyz));
    if light_texel(7).w != 0.0 {
        let band = diffuse * 3.0;
        diffuse = (floor(band) + smoothstep(0.38, 0.62, fract(band))) / 3.0;
    }
    return light_texel(index + 1).rgb * diffuse;
}

// Sky radiance is not direct light at the receiver. Sample the reflected
// ray separately and never multiply it by the receiver's cloud shadow.
fn reflected_sky(world: vec2<f32>, direction: vec3<f32>) -> vec3<f32> {
    let elevation = smoothstep(0.0, 1.0, direction.z);
    let horizon = light_texel(10).rgb;
    let zenith = light_texel(11).rgb;
    // Celestial lobes live exclusively in direct specular.
    let clear_sky = mix(horizon, zenith, elevation);
    let enabled = light_texel(7).z;
    if enabled == 0.0 { return clear_sky; }
    let density = projected_cloud_density(vec3<f32>(world, 0.0), direction, light_texel(5), light_texel(6));
    let cloud_radiance = mix(horizon, zenith, 0.45) * vec3<f32>(1.25, 1.18, 1.07);
    return mix(clear_sky, cloud_radiance, density * 0.45);
}

fn ground_normal(slope: vec2<f32>) -> vec3<f32> {
    return normalize(vec3<f32>(-slope * light_texel(0).w, 1.0));
}

fn object_visibility(world: vec2<f32>, mapping: vec4<f32>) -> vec4<f32> {
    if mapping.z == 0.0 { return vec4<f32>(1.0); }
    let size = vec2<i32>(textureDimensions(object_shadows));
    let cell = vec2<i32>(floor((world - mapping.xy) / mapping.z));
    if any(cell < vec2<i32>(0)) || any(cell >= size) { return vec4<f32>(1.0); }
    return 1.0 - textureLoad(object_shadows, vec2(cell.x, size.y - 1 - cell.y), 0);
}

fn shadow_view() -> f32 { return light_texel(9).w; }

fn directional_visibility(receiver: vec3<f32>, geometry: vec2<f32>) -> vec2<f32> {
    let strength = light_texel(7).xy;
    let plane = light_texel(5);
    let shape = light_texel(6);
    return geometry * vec2<f32>(cloud_transmission(receiver, 1, strength.x, plane, shape),
        cloud_transmission(receiver, 3, strength.y, plane, shape));
}

// Local irradiance is evaluated at the same physical receiver. Emission
// bypasses ambient, direct light and cloud attenuation.
fn shade_receiver(albedo: vec3<f32>, normal: vec3<f32>, receiver: vec3<f32>,
                  material: u32, emission: vec3<f32>) -> vec3<f32> {
    return shade_with_visibility(albedo, normal, receiver, material, emission,
        select(0.0, 1.0, receiver.z > 0.0));
}

fn shade_with_visibility(albedo: vec3<f32>, normal: vec3<f32>, receiver: vec3<f32>,
                  material: u32, emission: vec3<f32>, above_ground: f32) -> vec3<f32> {
    if gi_preview() { return indirect_light(receiver.xy); }
    if light_texel(10).w == 1.0 { return local_irradiance(receiver, normal); }
    if light_texel(10).w == 2.0 { return emission; }
    let ambient = light_texel(0);
    let plane = light_texel(5);
    let shape = light_texel(6);
    let strength = light_texel(7).xy;
    if shape.w == 1.0 { return vec3<f32>(cloud_density(receiver.xy, plane, shape)); }
    let sun = cloud_transmission(receiver, 1, strength.x, plane, shape);
    if shape.w == 2.0 { return vec3<f32>(sun); }
    let moon = cloud_transmission(receiver, 3, strength.y, plane, shape);
    let mapping = light_texel(9);
    let visibility = object_visibility(receiver.xy, mapping);
    if mapping.w == 1.0 { return vec3<f32>(visibility.x); }
    if mapping.w == 2.0 { return vec3<f32>(visibility.y); }
    if mapping.w == 3.0 { return vec3<f32>(visibility.z); }
    if mapping.w == 8.0 { return vec3<f32>(sun,moon,0.); }
    if mapping.w == 9.0 { return vec3<f32>(sun*visibility.x,moon*visibility.y,0.); }
    if mapping.w == 12.0 {
        let marker = 1.-visibility.w;
        if marker > 0.9 { return vec3(1.,0.,0.); }
        if marker > 0.4 { return vec3(1.,1.,0.); }
        if marker > 0.1 { return vec3(0.,1.,1.); }
        return albedo*0.45 + vec3(0.,1.-min(visibility.x,visibility.y),0.);
    }
    if mapping.w == 13.0 { return vec3(1.-above_ground); }
    if mapping.w >= 4.0 { return vec3<f32>(1.-visibility.w); }
    // The field represents the ground plane. Elevated pixels keep their
    // own cloud projection instead of receiving their own caster's shadow.
    let geometry = mix(visibility.rgb, vec3<f32>(1.0), above_ground);
    let solar = sun * geometry.x * directional(normal, 1);
    let lunar = moon * geometry.y * directional(normal, 3);
    var response = albedo;
    var highlight = vec3(0.0);
    if material == 4u {
        // The two green swatches scatter yellow light on sunlit grass tips.
        let tips = smoothstep(0.40, 0.65, albedo.g);
        response = albedo * vec3(1.0, 1.09, 0.19)
            + vec3(0.30 + 0.26*tips, 0.04*tips, 0.0) * albedo.g * smoothstep(0.25, 0.94, sun * geometry.x);
        response.r += albedo.g * 0.67 * (1.0 - smoothstep(0.0, 0.47, light_texel(1).z));
        highlight = lunar * vec3(0.03, 0.06, 0.22) * albedo.g;
    } else if material == 3u {
        response *= vec3(0.95, 0.70, 0.67);
    } else if material == 8u {
        let rim = smoothstep(0.26, 0.41, dot(normal.xy, light_texel(1).xy));
        let edge = smoothstep(0.26, 0.41, dot(normal.xy, light_texel(3).xy));
        highlight = min(solar, vec3(1.5)) * rim * vec3(0.55, 0.30, 0.09) + lunar * edge * 0.98;
        highlight += albedo * ambient.rgb * vec3(1.2, 1.1, 0.55);
        response *= 1.32;
    } else if material == 5u || material == 6u || material == 7u {
        // A narrow, light-facing lip on crowns and stone bevels. Preserve ink.
        let dir = light_texel(1).xy;
        let across = dot(normal.xy, dir) / max(length(dir), 0.45);
        let ink = smoothstep(0.008, 0.085, albedo.g);
        let leaf = material != 6u;
        let rim = select(smoothstep(0.26, 0.50, across), smoothstep(0.47, 0.70, across), leaf);
        let tint = select(vec3(0.68, 0.29, 0.06), vec3(0.55, 0.46, 0.085), leaf);
        highlight = min(solar, vec3(1.6)) * rim * tint * ink;
        let silver = smoothstep(0.27, 0.43, dot(normal.xy, light_texel(3).xy));
        highlight += lunar * silver * ink * vec3(0.56, 0.8, 1.1);
        if leaf {
            response *= vec3(1.42, 1.22, 0.67);
            highlight += albedo * ambient.rgb * 0.24;
        } else {
            response *= vec3(0.91, 0.80, 0.93);
            // Cool reflected skylight on horizontal rock, darken vertical faces.
            highlight += ambient.rgb * albedo * (0.34 * normal.z);
        }
    }
    return albedo * (ambient.rgb * geometry.z + lunar + local_irradiance(receiver, normal)
        + indirect_light(receiver.xy)) + response * solar + highlight + emission;
}

// Ground-field visibility is representative near the base of a proxy.
// Fade it on raised hits rather than reprojecting the proxy onto itself.
fn reflection_hit(albedo: vec3<f32>, hit: vec3<f32>) -> vec3<f32> {
    let ground = object_visibility(hit.xy, light_texel(9)).rgb;
    let visibility = mix(ground, vec3<f32>(1.0), smoothstep(0.0, 8.0, hit.z));
    let direct = directional_visibility(hit, visibility.xy);
    let up = vec3<f32>(0.0, 0.0, 1.0);
    return albedo * (light_texel(0).rgb * visibility.z
        + direct.x * directional(up, 1) + direct.y * directional(up, 3) + local_irradiance(hit, up));
}

fn shade_diffuse(albedo: vec3<f32>, slope: vec2<f32>, world: vec2<f32>) -> vec3<f32> {
    return shade_receiver(albedo, ground_normal(slope), vec3<f32>(world, 0.0), 0u, vec3<f32>(0.0));
}
