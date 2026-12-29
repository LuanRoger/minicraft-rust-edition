import package::shaders::lighting::{light_texel, SKY_PLANES};
import package::shaders::lighting::clouds::{value_noise, lattice_value};

// A few octaves of rounded, overlapping tops. Integer frequency ratios
// keep the entire bank periodic when the projected coordinates wrap.
fn density(p: vec2<f32>) -> f32 {
    let mass = value_noise(p);
    let lobes = value_noise(p * 3. + vec2(13.,91.));
    let fringe = value_noise(p * 7. + vec2(71.,31.));
    return 0.70 * mass + 0.23 * lobes + 0.07 * fringe;
}

fn atmosphere(world: vec2<f32>) -> vec3<f32> {
    let planes = light_texel(SKY_PLANES);
    let sun = light_texel(1).xyz;
    let moon = light_texel(3).xyz;
    let horizon = light_texel(10).rgb;
    let zenith = light_texel(11).rgb;
    let dusk = 1.0 - smoothstep(0.0,0.42,abs(sun.z));
    let direction = mix(moon,sun,smoothstep(-0.13,0.07,sun.z));
    let far = (world + planes.zw) / vec2(32.,16.);
    let near = (world + planes.xy) / vec2(64.,32.);
    let air = zenith * vec3(0.42,0.69,1.13) + horizon * (0.042 + dusk * 0.14);
    let distant = 0.75 * value_noise(far) + 0.25 * value_noise(far * 3.);
    let haze = floor(smoothstep(0.39,0.76,distant) * 5.) * 0.2;
    let background = air + horizon * vec3(0.17,0.16,0.14) * haze;

    let p = near + 0.09 * value_noise(near * 2.);
    let slope = direction.xy * 0.21 + vec2(0.,0.19);
    let diffuse = horizon * vec3(0.27,0.34,0.38) + zenith * 0.49;
    let direct = light_texel(2).rgb * (0.20 + 0.08 * dusk) + light_texel(4).rgb * 0.25;
    // Oblique front-to-back integration through crown, core and base.
    // A second density tap towards the light shades folds between lobes.
    var visibility = 1.;
    var illuminated = 0.;
    for (var i = 0; i < 3; i++) {
        let h = f32(i) * 0.5;
        let uv = p + vec2(0.045,0.40) * h;
        let edge = 0.49 + 0.37 * (h - 0.61) * (h - 0.61);
        let h0 = density(uv);
        let opacity = smoothstep(edge - 0.03,edge + 0.055,h0);
        let shade = density(uv + slope);
        let light = clamp(0.82 - 0.62 * h + (h0 - shade) * 2.5,0.,1.);
        illuminated += visibility * opacity * light;
        visibility *= 1. - opacity;
    }
    let lit = floor(illuminated * 5. + 0.5) / 5.;
    return mix(diffuse,background,floor(visibility * 4. + 0.5) * 0.25) + lit * direct;
}

// Slow circulation beneath the crust; share the broad heat field with the bank.
fn convection(p: vec2<f32>, seconds: f32) -> vec3<f32> {
    let t = seconds * (6.2831853 / 128.);
    let drift = vec2(sin(3. * t), cos(5. * t));
    let warp = vec2(value_noise(p + drift * 0.43), value_noise(p - drift * 0.32 + 74.)) - 0.5;
    let q = p + warp * 0.74 + vec2(sin(7. * t),cos(4. * t)) * 0.12;
    return vec3(q,value_noise(q + vec2(31.,17.)));
}

fn lava(p: vec2<f32>, seconds: f32, pool: f32, art: vec3<f32>) -> vec3<f32> {
    let t = seconds * (6.2831853 / 128.);
    let field = convection(p,seconds);
    let q = field.xy;
    let eddy = value_noise(q * 2. + vec2(sin(6. * t),cos(9. * t)) * 0.27);
    let grain = value_noise(q * 8.);
    let crust = value_noise(q * 4. + eddy + grain * 0.27);
    let crack = 1. - smoothstep(0.01,0.10,abs(crust - 0.52));
    let heat = 0.52 * field.z + 0.32 * eddy + 0.16 * grain - 0.17 * (1. - pool);
    let seam = crack * (0.55 + 0.45 * smoothstep(0.28,0.64,heat));
    let temp = floor(clamp(heat + seam * 0.17,0.,1.) * 10.) / 10.;
    let plate = 1. - smoothstep(0.26,0.43,heat + (crust - 0.5) * 0.52 + seam * 0.35);
    let fleck = step(0.2,art.g);
    let base = art * vec3(1.29,0.62,0.30);
    var molten = base + vec3(1.1,0.56,0.03) * temp * temp
        + vec3(0.45,0.20,0.035) * seam + vec3(0.64,0.48,0.14) * fleck * temp;
    // A small gas pocket swells and breaks through hotter patches.
    let cell = vec2<i32>(floor(p));
    let seed = lattice_value(cell);
    let age = fract(seconds * (0.125 + floor(seed * 5.) / 32.) + 13. * seed);
    if age < 0.18 {
        let center = 0.28 + 0.44 * vec2(seed, lattice_value(cell + vec2(59,17)));
        let delta = (fract(p) - center) * vec2(32.,42.);
        let radius = 1. + floor(age * 18.);
        let dist = length(delta);
        if dist < radius {
            let rim = dist > radius - 1. || delta.y > radius * 0.35;
            let bulge = select(vec3(-0.46,-0.12,0.),vec3(0.92,0.48,0.09),rim);
            molten += bulge * smoothstep(0.36,0.52,field.z) * (1. - smoothstep(0.13,0.18,age));
        }
    }
    return mix(molten,vec3(0.15,0.011,0.013) + base * 0.19 + vec3(0.40,0.07,0.008) * grain,plate);
}
