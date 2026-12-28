// Match the period used when uploading the wind displacement.
fn lattice_value(cell: vec2<i32>) -> f32 {
    let p = vec2<u32>(cell & vec2<i32>(4095));
    var n = (p.x * 1597334677u) ^ (p.y * 3812015801u) ^ 0x4bdca479u;
    n = (n ^ (n >> 16u)) * 0x7feb352du;
    return f32((n ^ (n >> 15u)) & 65535u) / 65535.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = mix(lattice_value(cell), lattice_value(cell + vec2<i32>(1, 0)), f.x);
    let b = mix(lattice_value(cell + vec2<i32>(0, 1)), lattice_value(cell + vec2<i32>(1, 1)), f.x);
    return mix(a, b, f.y);
}

// plane: wind offset in noise cells, inverse feature size, altitude.
// shape: coverage, contrast, edge softness, debug view.
fn cloud_density(position: vec2<f32>, plane: vec4<f32>, shape: vec4<f32>) -> f32 {
    let p = position * plane.z - plane.xy;
    let noise = 0.65 * value_noise(p) + 0.26 * value_noise(p * 2.0 + vec2<f32>(53.0, 91.0))
        + 0.09 * value_noise(p * 4.0 + vec2<f32>(35.0, 17.0));
    let density = clamp((noise - 0.5) * shape.y + 0.5, 0.0, 1.0);
    // Interpolating noise octaves concentrates the values near 0.5.
    // Pull the threshold toward the mean but preserve clear/opaque endpoints.
    let c = 1.0 - 2.0 * shape.x;
    let threshold = 0.5 + c * mix(0.15, 0.5 + shape.z, c*c*c*c);
    return smoothstep(threshold - shape.z, threshold + shape.z, density);
}

// Reusable for reflected rays. Fade near the horizon; downward rays miss.
fn projected_cloud_density(receiver: vec3<f32>, direction: vec3<f32>, plane: vec4<f32>, shape: vec4<f32>) -> f32 {
    let gap = plane.w - receiver.z;
    if direction.z <= 0.0 || gap <= 0.0 { return 0.0; }
    let distance = min(gap / max(direction.z, 0.001), 1536.0);
    let fade = smoothstep(0.0, 0.36, direction.z);
    return fade * cloud_density(receiver.xy + direction.xy * distance, plane, shape);
}
