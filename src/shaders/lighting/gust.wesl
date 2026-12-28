// The two reduced phases use the same world axes as Clouds::gust.
fn wind_pulse(p: vec2<f32>, wind: vec4<f32>) -> f32 {
    let a = dot(p, vec2<f32>(1.0 / 320.0, 1.0 / 512.0)) + wind.x;
    let b = dot(p, vec2<f32>(-1.0 / 448.0, 1.0 / 256.0)) + wind.y;
    return 0.72 * sin(6.2831853 * a) + 0.28 * sin(6.2831853 * b);
}

fn crown_sway(center: vec2<f32>, wind: vec4<f32>) -> f32 {
    // Local origin shifts are multiples of 320 tiles. Keep plant phase stable.
    let cell = vec2<u32>(vec2<i32>(floor(center / 16.0)) & vec2<i32>(63));
    let jitter = f32((cell.x * 19u + cell.y * 23u) & 31u) - 15.5;
    let speed = wind.z + 0.4 * wind.w;
    return clamp(speed * 0.085, -1.5, 1.5) * (0.55 + wind_pulse(center + jitter, wind));
}

fn strip_offset(row: f32, crown: f32) -> i32 {
    let t = clamp((12.0 - row) / 12.0, 0.0, 1.0);
    return i32(round(crown * t * t));
}

fn plant_pixel(layer: u32, pixel: vec2<u32>, world: vec2<f32>, wind: vec4<f32>, contact: vec4<f32>) -> vec3<u32> {
    let first = layer - (layer - 73u) % 4u;
    let col = (layer - first) % 2u;
    let row = (layer - first) / 2u * 8u + pixel.y;
    let center = floor(world / 16.0) * 16.0 + 8.0;
    let d = center - contact.xy;
    var push = 0.0;
    if contact.w == 1.0 && dot(d, d) < 1.0 { push = contact.z; }
    if contact.w == 0.5 { push = sign(d.x) * 1.8 * (1.0 - smoothstep(10.0, 23.0, length(d))); }
    var shift = i32(round(push * clamp((14.0 - f32(row)) / 9.0, 0.0, 1.0)));
    if layer < 85u { shift = strip_offset(f32(row), crown_sway(center, wind) + push); }
    let x = u32(clamp(i32(col * 8u + pixel.x) - shift, 0, 15));
    return vec3<u32>(x % 8u, pixel.y, first + row / 8u * 2u + x / 8u);
}
