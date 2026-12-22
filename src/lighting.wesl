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

fn shade_diffuse(albedo: vec3<f32>, slope: vec2<f32>, world: vec2<f32>) -> vec3<f32> {
    let ambient = light_texel(0);
    let plane = light_texel(5);
    let shape = light_texel(6);
    let strength = light_texel(7).xy;
    let receiver = vec3<f32>(world, 0.0);
    if shape.w == 1.0 { return vec3<f32>(cloud_density(world, plane, shape)); }
    let sun = cloud_transmission(receiver, 1, strength.x, plane, shape);
    if shape.w == 2.0 { return vec3<f32>(sun); }
    let moon = cloud_transmission(receiver, 3, strength.y, plane, shape);
    let normal = normalize(vec3<f32>(-slope * ambient.w, 1.0));
    return albedo * (ambient.rgb + sun * directional(normal, 1) + moon * directional(normal, 3));
}
