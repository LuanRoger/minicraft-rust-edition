// Shared verbatim by the surface material and the native ray-query shader.
fn lattice(p: vec2<f32>) -> vec2<f32> {
    let wrapped = vec2<f32>(vec2<i32>(p) & vec2<i32>(255));
    var v = fract(wrapped.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    v += dot(v, v.yzx + 33.33);
    return fract((v.xx + v.yz) * v.zy) * 2.0 - 1.0;
}

fn flow(p: vec2<f32>) -> vec2<f32> {
    let cell = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let south = mix(lattice(cell), lattice(cell + vec2<f32>(1.0, 0.0)), w.x);
    let north = mix(lattice(cell + vec2<f32>(0.0, 1.0)), lattice(cell + 1.0), w.x);
    return mix(south, north, w.y);
}

fn surface_normal(world_pixel: vec2<f32>, time: f32, waves: array<vec4<f32>, 3>, rate: f32,
        variation: f32, phases: vec4<f32>, offset: vec4<f32>, wind: vec4<f32>,
        wake: vec2<f32>) -> vec3<f32> {
    if waves[0].w == 0.0 { return vec3<f32>(0.0, 0.0, 1.0); }
    let angle = time * rate;
    let drift = vec2<f32>(cos(angle), sin(angle));
    let field = world_pixel + offset.xy - offset.zw;
    let swell = flow(field / 27.0 + drift) * variation;
    let ripple = flow(field / 9.0 - drift.yx * 1.7) * variation;
    let position = world_pixel + 5.0 * swell + 1.5 * ripple;
    // Analytic derivative of height = amplitude * sin(dot(k, p) - omega*t).
    var slope = waves[0].w * (0.08 * swell + 0.15 * ripple);
    for (var i = 0u; i < 3u; i++) {
        let wave = waves[i];
        let phase = dot(wave.xy, position) + phases[i] - wave.z * time;
        slope += wave.xy * (wave.w * cos(phase));
    }
    let pulse = sin(6.2831853 * (dot(world_pixel, vec2<f32>(1.0 / 320.0, 1.0 / 512.0)) + wind.x));
    let response = clamp(wind.zw * 0.0018, vec2<f32>(-0.05), vec2<f32>(0.05));
    return normalize(vec3<f32>(-slope + response * pulse + wake, 1.0));
}

fn wake_slope(world_pixel: vec2<f32>, wakes: array<vec4<f32>, 4>) -> vec2<f32> {
    var slope = vec2<f32>(0.0);
    if wakes[0].w > 0.0 {
        for (var j = 0u; j < 4u; j++) {
            let d = world_pixel - wakes[j].xy;
            let radius = length(d);
            let age = wakes[j].z;
            let phase = radius - (3.0 + age * 30.0);
            if abs(phase) < 5.0 {
                let envelope = (1.0 - abs(phase) * 0.2) * (1.0 - age / 0.72);
                slope += d / max(radius, 1.0) * sin(phase) * (0.55 * envelope * wakes[j].w);
            }
        }
    }
    return -slope;
}

const REFLECTION_CELL_SIZE: f32 = 2.0;

fn reflection_origin(cell: vec2<i32>) -> vec3<f32> {
    let world = (vec2<f32>(cell) + 0.5) * REFLECTION_CELL_SIZE + 0.5;
    return vec3<f32>(world, 0.03);
}

fn reflection_texel(cell: vec2<i32>, size: vec2<i32>) -> vec2<i32> {
    return ((cell % size) + size) % size;
}
