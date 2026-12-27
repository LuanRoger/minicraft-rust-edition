struct EffectWind {
    drag: f32,
    turbulence: f32,
    gravity: f32,
    terminal_speed: f32,
}

struct Wind {
    ground: vec2<f32>,
    altitude_gain: f32,
    gust: f32,
    effects: array<EffectWind, 2>,
}

const WIND_SEED = 0x535f4035u;

fn mix_bits(bits: u32) -> u32 {
    var x = bits;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return x ^ (x >> 16u);
}

fn potential(cell: vec2<i32>, seed: u32) -> f32 {
    let bits = mix_bits(seed ^ bitcast<u32>(cell.x) * 0x9e3779b9u ^ bitcast<u32>(cell.y) * 0x85ebca6bu);
    return f32(bits >> 8u) * (1.0 / 16777216.0);
}

// Analytical derivative of quintic interpolation of four lattice values.
// The derivative vanishes at lattice boundaries on the corresponding axis.
fn curl(p: vec2<f32>, origin: vec2<i32>, seed: u32) -> vec2<f32> {
    let corner = floor(p);
    let cell = vec2<i32>(corner) + origin;
    let f = p - corner;
    let blend = f * f * f * (f * (6.0 * f - 15.0) + 10.0);
    let slope = 30.0 * f * f * (f - 1.0) * (f - 1.0);
    let a = potential(cell, seed);
    let b = potential(cell + vec2(1, 0), seed);
    let c = potential(cell + vec2(0, 1), seed);
    let d = potential(cell + vec2(1, 1), seed);
    return vec2(mix(c - a, d - b, blend.x) * slope.y, -mix(b - a, d - c, blend.y) * slope.x);
}

fn world_curl(position: vec2<f32>, tick: u32, seed: u32) -> vec2<f32> {
    let seconds = f32(tick) / 60.0;
    let broad = (position + vec2<f32>(input.origin % 112) - seconds * vec2(3.1, 1.3)) / 112.0;
    let fine = (position + vec2<f32>(input.origin % 43) - seconds * vec2(-1.1, 2.3)) / 43.0;
    // Weights are on cell-space derivatives; equivalently the scalar
    // potentials are scaled by their wavelengths before differentiation.
    return 0.68 * curl(broad, input.origin / 112, seed ^ WIND_SEED)
         + 0.32 * curl(fine, input.origin / 43, seed ^ 0xd2c589a7u);
}

fn target_wind(particle: Particle, tick: u32, first_tick: u32, seed: u32, wind: Wind, response: EffectWind) -> vec2<f32> {
    let gust = wind_pulse(particle.position, input.steps[tick - first_tick].gust);
    let altitude = 1.0 + wind.altitude_gain * smoothstep(0.0, 64.0, particle.height);
    let sensitivity = 0.8 + 0.4 * random(particle.seed, 7u);
    let flow = wind.ground * altitude * (1.0 + wind.gust * gust)
        + turbulence(particle.position, tick, first_tick, seed) * (response.turbulence * sensitivity);
    // Avoid division by zero and bound the target even under maximum settings.
    return flow * (48.0 / max(length(flow), 48.0));
}
