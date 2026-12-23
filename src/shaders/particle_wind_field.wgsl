@group(0) @binding(4) var wind_samples: texture_2d_array<f32>;
@group(0) @binding(5) var wind_sampler: sampler;
@group(0) @binding(6) var wind_output: texture_storage_2d_array<rgba16float, write>;

const WIND_TICKS = 3u;
const GRID_SPACING = 8.0;

fn field_start(tick: u32) -> u32 {
    return tick - tick % WIND_TICKS;
}

@compute @workgroup_size(8, 8)
fn generate_wind_field(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(wind_output);
    let position = (vec2<f32>(id.xy) + 0.5 - vec2<f32>(size) * 0.5) * GRID_SPACING;
    let tick = field_start(input.first_tick) + id.z * WIND_TICKS;
    textureStore(wind_output, id.xy, id.z, vec4(world_curl(position, tick, input.seed), 0.0, 0.0));
}

fn turbulence(position: vec2<f32>, tick: u32, first_tick: u32, seed: u32) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(wind_samples));
    let margin = size.x * GRID_SPACING * 0.5 - max(abs(position.x), abs(position.y));
    if margin <= GRID_SPACING {
        return world_curl(position, tick, seed);
    }
    let uv = position / (size * GRID_SPACING) + 0.5;
    let offset = tick - field_start(first_tick);
    let layer = i32(offset / WIND_TICKS);
    let alpha = f32(offset % WIND_TICKS) / f32(WIND_TICKS);
    let a = textureSampleLevel(wind_samples, wind_sampler, uv, layer, 0.0).xy;
    let b = textureSampleLevel(wind_samples, wind_sampler, uv, layer + 1, 0.0).xy;
    let cached = mix(a, b, alpha);
    if margin >= 3.0 * GRID_SPACING {
        return cached;
    }
    return mix(world_curl(position, tick, seed), cached, smoothstep(GRID_SPACING, 3.0 * GRID_SPACING, margin));
}
