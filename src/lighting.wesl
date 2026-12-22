import package::lighting::clouds::{cloud_density, projected_cloud_density};

@group(constants::MATERIAL_BIND_GROUP) @binding(7) var lights: texture_2d<f32>;

fn light_texel(index: i32) -> vec4<f32> {
    return textureLoad(lights, vec2<i32>(index, 0), 0);
}

fn cloud_transmission(receiver: vec3<f32>, index: i32, strength: f32, plane: vec4<f32>, shape: vec4<f32>) -> f32 {
    if strength == 0.0 || all(light_texel(index + 1).rgb == vec3<f32>(0.0)) { return 1.0; }
    return 1.0 - strength * projected_cloud_density(receiver, light_texel(index).xyz, plane, shape);
}

fn directional(normal: vec3<f32>, index: i32) -> vec3<f32> {
    return light_texel(index + 1).rgb * max(0.0, dot(normal, light_texel(index).xyz));
}

// Sky radiance is not direct light at the receiver. Sample the reflected
// ray separately and never multiply it by the receiver's cloud shadow.
fn reflected_cloud_sky(clear_sky: vec3<f32>, world: vec2<f32>, direction: vec3<f32>) -> vec3<f32> {
    let enabled = light_texel(7).z;
    if enabled == 0.0 { return clear_sky; }
    let density = projected_cloud_density(vec3<f32>(world, 0.0), direction, light_texel(5), light_texel(6));
    let cloud_radiance = vec3<f32>(0.69, 0.76, 0.82);
    return mix(clear_sky, cloud_radiance, density * 0.45);
}

fn ground_normal(slope: vec2<f32>) -> vec3<f32> {
    return normalize(vec3<f32>(-slope * light_texel(0).w, 1.0));
}

// Local irradiance is evaluated at the same physical receiver. Emission
// bypasses ambient, direct light and cloud attenuation.
fn shade_receiver(albedo: vec3<f32>, normal: vec3<f32>, receiver: vec3<f32>,
                  local_light: vec3<f32>, emission: vec3<f32>) -> vec3<f32> {
    let ambient = light_texel(0);
    let plane = light_texel(5);
    let shape = light_texel(6);
    let strength = light_texel(7).xy;
    if shape.w == 1.0 { return vec3<f32>(cloud_density(receiver.xy, plane, shape)); }
    let sun = cloud_transmission(receiver, 1, strength.x, plane, shape);
    if shape.w == 2.0 { return vec3<f32>(sun); }
    let moon = cloud_transmission(receiver, 3, strength.y, plane, shape);
    let direct = sun * directional(normal, 1) + moon * directional(normal, 3);
    return albedo * (ambient.rgb + direct + local_light) + emission;
}

fn shade_diffuse(albedo: vec3<f32>, slope: vec2<f32>, world: vec2<f32>) -> vec3<f32> {
    return shade_receiver(albedo, ground_normal(slope), vec3<f32>(world, 0.0), vec3<f32>(0.0), vec3<f32>(0.0));
}
