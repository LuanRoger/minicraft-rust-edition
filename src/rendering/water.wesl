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
    foam: vec4<f32>,
    coast: vec4<f32>,
    absorption: vec3<f32>,
    depth_scale: f32,
    clock: vec2<f32>,
    drift: f32,
    variation: f32,
    banded: u32,
    show_normals: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var field: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var depth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> settings: Surface;

fn lattice(p: vec2<f32>) -> vec2<f32> {
    var v = fract(p.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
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

fn surface_normal(world_pixel: vec2<f32>, time: f32) -> vec3<f32> {
    let angle = time * settings.drift;
    let drift = vec2<f32>(cos(angle), sin(angle));
    let swell = flow(world_pixel / 27.0 + drift) * settings.variation;
    let ripple = flow(world_pixel / 9.0 - drift.yx * 1.7) * settings.variation;
    let position = world_pixel + 5.0 * swell + 1.5 * ripple;
    // Analytic derivative of height = amplitude * sin(dot(k, p) - omega*t).
    var slope = settings.waves[0].w * (0.08 * swell + 0.15 * ripple);
    for (var i = 0u; i < 3u; i++) {
        let wave = settings.waves[i];
        let phase = dot(wave.xy, position) - wave.z * time;
        slope += wave.xy * (wave.w * cos(phase));
    }
    return normalize(vec3<f32>(-slope, 1.0));
}

// Match shore.rs: west, east, south, north, then SW, SE, NW, NE.
// Exact distances near the edge keep thin channels and diagonal contacts.
fn shore_distance(p: vec2<f32>, neighbors: u32, coarse: f32) -> f32 {
    if neighbors == 0u {
        return coarse;
    }
    let opposite = 1.0 - p;
    var d = 1.0;
    if (neighbors & 1u) != 0u { d = min(d, p.x); }
    if (neighbors & 2u) != 0u { d = min(d, opposite.x); }
    if (neighbors & 4u) != 0u { d = min(d, p.y); }
    if (neighbors & 8u) != 0u { d = min(d, opposite.y); }
    if (neighbors & 16u) != 0u { d = min(d, length(p)); }
    if (neighbors & 32u) != 0u { d = min(d, length(vec2<f32>(opposite.x, p.y))); }
    if (neighbors & 64u) != 0u { d = min(d, length(vec2<f32>(p.x, opposite.y))); }
    if (neighbors & 128u) != 0u { d = min(d, length(opposite)); }
    return mix(d, coarse, smoothstep(0.5, 1.0, d));
}

fn noise(p: vec2<f32>) -> f32 {
    var v = fract(vec3<f32>(p.xyx) * 0.1031);
    v += dot(v, v.yzx + 33.33);
    return fract((v.x + v.y) * v.z);
}

fn shoreline(color: vec3<f32>, world: vec2<f32>, distance: f32, time: f32, rim: bool) -> vec3<f32> {
    let reach = settings.coast.x;
    if distance >= reach { return color; }
    let t = time * settings.foam.z;
    let grain = noise(world);
    let variation = sin(dot(world, vec2<f32>(0.094, 0.133)) + 6.2831853 * t);
    // Increasing time moves a constant phase toward smaller shore distances.
    let phase = distance * 0.96 + t + 0.065 * variation;
    let crest = abs(fract(phase) - 0.5);
    let falloff = 1.0 - smoothstep(0.0, reach, distance);
    // Break long contour lines into shorter crests along the bank.
    let coverage = smoothstep(-0.55, 0.48, flow(world / 20.0 + vec2<f32>(variation * 0.25, 0.0)).x);
    let wave = (1.0 - smoothstep(0.022, 0.105, crest)) * falloff * coverage;
    let pulse = sin(6.2831853 * (t + 0.065 * variation));
    let width = settings.foam.x * (0.87 + 0.31 * pulse + 0.19 * variation);
    // The authored border cuts into the tile; start foam on its wet rim.
    let pixels = select(max(distance * settings.foam.w - 1.5, 0.0), 0.0, rim);
    let foam = 1.0 - smoothstep(width - 0.5, width + 0.5, pixels + grain * 1.5);
    let amount = max(settings.foam.y * foam * (0.6 + 0.4 * grain),
                     settings.coast.y * wave * (0.65 + 0.35 * grain));
    return mix(color, vec3<f32>(0.79, 0.98, 0.94), round(amount * 16.0) / 16.0);
}

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let size = textureDimensions(field);
    let interior = size - vec2<u32>(2u);
    let uv = vec2<f32>(input.uv.x, 1.0 - input.uv.y);
    let tile_pos = uv * vec2<f32>(interior);
    let cell = min(vec2<u32>(tile_pos), interior - 1u);
    let masks = textureLoad(field, cell + 1u, 0);
    if masks.r == 0.0 {
        discard;
    }

    // The packed terrain layer already encodes which shore and background
    // belong here. Its RGB cutouts are land even within a wet tile.
    let grid = textureDimensions(tiles);
    let q = min(vec2<u32>(uv * vec2<f32>(grid)), grid - 1u);
    var atlas_time = globals.time;
    var time = (globals.time * settings.clock.x + settings.clock.y) % 3600.0;
    if settings.time_steps > 0.0 {
        atlas_time = floor(atlas_time * settings.time_steps) / settings.time_steps;
        time = floor(time * settings.time_steps) / settings.time_steps;
    }
    var layer = textureLoad(tiles, q, 0).r;
    if layer < 4u {
        let frame = u32(atlas_time * settings.frame_rate) % 8u;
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

    let fields = textureSampleLevel(field, depth_sampler, (tile_pos + 1.0) / vec2<f32>(size), 0.0);
    let depth = fields.g;
    let sand = settings.sand_layer + q.x % 2u + 2u * (1u - q.y % 2u);
    let bed = textureLoad(atlas, pixel, sand, 0).rgb;
    // The sRGB atlas is decoded to linear light by textureLoad.
    let shallow = mix(vec3<f32>(0.04, 0.42, 0.51), bed * vec3<f32>(0.32, 0.68, 1.1), 0.32);
    let deep = vec3<f32>(0.018, 0.125, 0.31);
    let transmission = exp(-settings.absorption * (depth * settings.depth_scale));
    var color = mix(deep, shallow, transmission);
    if settings.banded != 0u {
        let band = floor(depth * 8.0 + 0.5) / 8.0;
        let near = mix(vec3<f32>(0.027, 0.53, 0.57), vec3<f32>(0.015, 0.18, 0.52), min(2.0 * band, 1.0));
        let surface = mix(near, vec3<f32>(0.009, 0.036, 0.19), max(2.0 * band - 1.0, 0.0));
        color = mix(surface, bed * vec3<f32>(0.43, 0.84, 1.1), 0.52 * (1.0 - smoothstep(0.0, 0.625, band)));
    }
    let world = floor(input.world_position.xy) + 0.5;
    let normal = surface_normal(world, time);
    if settings.show_normals != 0u {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    let facing = max(dot(normal, settings.half_vector), 0.0);
    let specular = pow(facing, settings.exponent);
    color *= 1.0 + 1.25 * dot(normal.xy, settings.half_vector.xy);
    color = mix(color, vec3<f32>(0.79, 0.96, 1.0), settings.intensity * specular);
    if art.g > 0.15 {
        color = mix(color, vec3<f32>(0.48, 0.87, 0.94), 0.045);
    } else if art.b < 0.5 {
        color *= 0.78;
    }
    let distance = shore_distance(fract(tile_pos), u32(round(masks.a * 255.0)), fields.b * settings.coast.z);
    return vec4<f32>(shoreline(color, world, distance, time, art.b < 0.5), 1.0);
}
