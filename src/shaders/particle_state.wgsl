struct Particle {
    position: vec2<f32>,
    velocity: vec2<f32>,
    height: f32,
    vertical_velocity: f32,
    age: f32,
    lifetime: f32,
    rotation: f32,
    angular_velocity: f32,
    size: f32,
    seed: u32,
    color: vec4<f32>,
}

// The alpha batch reserves the full 8 px frame for streaks.
const RAIN_SIZE = 8.0;
const SPLASH_SIZE = 3.0;

fn firefly_pulse(particle: Particle) -> f32 {
    let phase = f32(particle.seed & 65535u) / 65536.0;
    let wave = 0.5 + 0.5 * sin(6.2831853 * (phase + 0.7 * particle.age));
    let fade = smoothstep(0.0, 0.2, particle.age)
        * smoothstep(0.0, 0.3, particle.lifetime - particle.age);
    return (0.5 + 0.5 * wave) * fade;
}
