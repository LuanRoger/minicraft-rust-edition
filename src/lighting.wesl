@group(constants::MATERIAL_BIND_GROUP) @binding(7) var lights: texture_2d<f32>;

fn directional(normal: vec3<f32>, index: i32) -> vec3<f32> {
    let direction = textureLoad(lights, vec2<i32>(index, 0), 0).xyz;
    let radiance = textureLoad(lights, vec2<i32>(index + 1, 0), 0).rgb;
    return radiance * max(0.0, dot(normal, direction));
}

fn diffuse(slope: vec2<f32>) -> vec3<f32> {
    let ambient = textureLoad(lights, vec2<i32>(0), 0);
    let normal = normalize(vec3<f32>(-slope * ambient.w, 1.0));
    return ambient.rgb + directional(normal, 1) + directional(normal, 3);
}
