import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import bevy_sprite_render::mesh2d::view_bindings::globals;

struct Surface {
    waves: array<vec4<f32>, 3>,
    half_vector: vec3<f32>,
    exponent: f32,
    intensity: f32,
    frame_rate: f32,
    time_steps: f32,
    sand_layer: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var field: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var depth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> settings: Surface;

fn surface_normal(world_pixel: vec2<f32>, time: f32) -> vec3<f32> {
    // Analytic derivative of height = amplitude * sin(dot(k, p) - omega*t).
    var slope = vec2<f32>(0.0);
    for (var i = 0u; i < 3u; i++) {
        let wave = settings.waves[i];
        let phase = dot(wave.xy, world_pixel) - wave.z * time;
        slope += wave.xy * (wave.w * cos(phase));
    }
    return normalize(vec3<f32>(-slope, 1.0));
}

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let size = textureDimensions(field);
    let interior = size - vec2<u32>(2u);
    let uv = vec2<f32>(input.uv.x, 1.0 - input.uv.y);
    let tile_pos = uv * vec2<f32>(interior);
    let cell = min(vec2<u32>(tile_pos), interior - 1u);
    if textureLoad(field, cell + 1u, 0).r == 0.0 {
        discard;
    }

    // The packed terrain layer already encodes which shore and background
    // belong here. Its RGB cutouts are land even within a wet tile.
    let grid = textureDimensions(tiles);
    let q = min(vec2<u32>(uv * vec2<f32>(grid)), grid - 1u);
    var time = globals.time;
    if settings.time_steps > 0.0 {
        time = floor(time * settings.time_steps) / settings.time_steps;
    }
    var layer = textureLoad(tiles, q, 0).r;
    if layer < 4u {
        let frame = u32(time * settings.frame_rate) % 8u;
        if frame > 0u {
            // The final 28 layers hold the seven additional four-piece frames.
            layer += textureNumLayers(atlas) - (8u - frame) * 4u;
        }
    }
    let piece = textureDimensions(atlas);
    let pixel = min(vec2<u32>(input.uv * vec2<f32>(grid * piece)), grid * piece - 1u) % piece;
    let art = textureLoad(atlas, pixel, layer, 0);
    if art.a == 0.0 {
        return vec4<f32>(art.rgb, 1.0);
    }

    let depth = textureSampleLevel(field, depth_sampler, (tile_pos + 1.0) / vec2<f32>(size), 0.0).g;
    let band = floor(depth * 8.0 + 0.5) / 8.0;
    let shallows = vec3<f32>(0.027, 0.53, 0.57);
    let middle = vec3<f32>(0.015, 0.18, 0.52);
    let deep = vec3<f32>(0.009, 0.036, 0.19);
    let surface = mix(mix(shallows, middle, min(2.0 * band, 1.0)), deep, max(2.0 * band - 1.0, 0.0));
    let sand = settings.sand_layer + q.x % 2u + 2u * (1u - q.y % 2u);
    let floor_color = textureLoad(atlas, pixel, sand, 0).rgb * vec3<f32>(0.43, 0.84, 1.1);
    let transmission = 0.52 * (1.0 - smoothstep(0.0, 0.625, band));
    var color = mix(surface, floor_color, transmission);
    let normal = surface_normal(floor(input.world_position.xy) + 0.5, time);
    let facing = max(dot(normal, settings.half_vector), 0.0);
    let specular = pow(facing, settings.exponent);
    // Keep small glints and discrete shading steps on the world pixel grid.
    let glint = floor(specular * 5.0) / 5.0;
    let shade = round(dot(normal.xy, settings.half_vector.xy) * 42.0);
    color *= 1.0 + 0.045 * shade;
    color = mix(color, vec3<f32>(0.79, 0.96, 1.0), settings.intensity * glint);
    if art.g > 0.15 {
        color = mix(color, vec3<f32>(0.48, 0.87, 0.94), 0.12);
    } else if art.b < 0.5 {
        color *= 0.78;
    }
    return vec4<f32>(color, 1.0);
}
