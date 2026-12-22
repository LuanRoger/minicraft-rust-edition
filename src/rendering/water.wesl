import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import bevy_sprite_render::mesh2d::view_bindings::globals;
import package::rendering::waves::{flow, surface_normal, reflection_texel};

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
    view: u32,
    optics: vec4<f32>,
    floor_visibility: f32,
    glow: f32,
    reflections: vec4<f32>,
    incident: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var field: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var depth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> settings: Surface;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var floor_scene: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var reflections: texture_2d<f32>;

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
    if max(settings.foam.y, settings.coast.y) == 0.0 || distance >= max(reach, 1.0) { return color; }
    let t = time * settings.foam.z;
    let grain = noise(world);
    let variation = sin(dot(world, vec2<f32>(0.094, 0.133)) + 6.2831853 * t);
    var wave = 0.0;
    if settings.coast.y > 0.0 && distance < reach {
        // Increasing time moves a constant phase toward smaller shore distances.
        let phase = distance * 0.96 + t + 0.065 * variation;
        let crest = abs(fract(phase) - 0.5);
        let falloff = 1.0 - smoothstep(0.0, reach, distance);
        // Break long contour lines into shorter crests along the bank.
        let coverage = smoothstep(-0.55, 0.48, flow(world / 20.0 + vec2<f32>(variation * 0.25, 0.0)).x);
        wave = (1.0 - smoothstep(0.022, 0.105, crest)) * falloff * coverage;
    }
    let pulse = sin(6.2831853 * (t + 0.065 * variation));
    let width = settings.foam.x * (0.87 + 0.31 * pulse + 0.19 * variation);
    // The authored border cuts into the tile; start foam on its wet rim.
    let pixels = select(max(distance * settings.foam.w - 1.5, 0.0), 0.0, rim);
    let foam = 1.0 - smoothstep(width - 0.5, width + 0.5, pixels + grain * 1.5);
    let amount = max(settings.foam.y * foam * (0.6 + 0.4 * grain),
                     settings.coast.y * wave * (0.65 + 0.35 * grain));
    return mix(color, vec3<f32>(0.79, 0.98, 0.94), round(amount * 16.0) / 16.0);
}

// Walk at most one source texel per step. An invalid sample anywhere along
// the displacement rejects the whole ray, including one-pixel sand bars.
fn refract_bed(screen: vec2<i32>, offset: vec2<i32>) -> vec4<f32> {
    let center = textureLoad(floor_scene, screen, 0);
    if center.a < 0.5 { return center; }
    let steps = max(abs(offset.x), abs(offset.y));
    var bed = center;
    for (var i = 1; i <= steps; i++) {
        let delta = vec2<i32>(round(vec2<f32>(offset) * (f32(i) / f32(steps))));
        let sample = textureLoad(floor_scene, screen + delta, 0);
        if sample.a < 0.5 { return sample; }
        bed = sample;
    }
    return bed;
}

// Procedural approximation: bright, moving ridges on the submerged floor.
fn caustic_light(world: vec2<f32>, time: f32, depth: f32) -> f32 {
    let angle = time * settings.drift;
    let p = world / 15.0 + vec2<f32>(sin(angle), cos(angle)) * 0.65;
    let pattern = flow(p) + 0.42 * flow(p.yx * 1.8 - vec2<f32>(cos(angle), sin(angle)));
    let ridge = 1.0 - smoothstep(0.0, 0.16, min(abs(pattern.x), abs(pattern.y)));
    return settings.optics.z * ridge * (1.0 - smoothstep(0.08, 0.68, depth));
}

// Four world-pixel taps spread strong glints only. No terrain, foam or
// scene-color samples contribute to this experimental glow.
fn glint_glow(world: vec2<f32>, time: f32) -> f32 {
    let offsets = array<vec2<f32>, 4>(
        vec2<f32>(-3.0, 0.0), vec2<f32>(3.0, 0.0),
        vec2<f32>(0.0, -3.0), vec2<f32>(0.0, 3.0));
    var sum = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let n = surface_normal(world + offsets[i], time, settings.waves, settings.drift, settings.variation);
        let glint = pow(max(dot(n, settings.half_vector), 0.0), settings.exponent);
        sum += smoothstep(0.15, 0.75, glint);
    }
    return 0.25 * sum * settings.glow * settings.intensity;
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
    if settings.view == 1u { return vec4<f32>(1.0); }

    let fields = textureSampleLevel(field, depth_sampler, (tile_pos + 1.0) / vec2<f32>(size), 0.0);
    let depth = fields.g;
    let distance = shore_distance(fract(tile_pos), u32(round(masks.a * 255.0)), fields.b * settings.coast.z);
    if settings.view == 2u { return vec4<f32>(vec3<f32>(depth), 1.0); }
    if settings.view == 3u { return vec4<f32>(vec3<f32>(distance / settings.coast.z), 1.0); }
    let sand = settings.sand_layer + q.x % 2u + 2u * (1u - q.y % 2u);
    let world = floor(input.world_position.xy) + 0.5;
    let normal = surface_normal(world, time, settings.waves, settings.drift, settings.variation);
    if settings.view == 4u {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    var bed = textureLoad(atlas, pixel, sand, 0).rgb;
    var bed_world = world;
    if settings.optics.x > 0.0 {
        let padding = settings.optics.w;
        let strength = settings.optics.x * smoothstep(0.0, 0.2, depth) * exp(-depth * settings.optics.y);
        let delta = round(clamp(normal.xy * strength, vec2<f32>(-padding), vec2<f32>(padding)));
        let screen = vec2<i32>(input.position.xy + padding);
        let source = refract_bed(screen, vec2<i32>(delta * vec2<f32>(1.0, -1.0)));
        let valid = source.a >= 0.5;
        bed = select(bed, source.rgb, valid);
        bed_world = select(world, world + delta, valid);
    }
    if settings.optics.z > 0.0 && depth < 0.68 {
        bed *= 1.0 + caustic_light(bed_world, time, depth);
    }
    // The sRGB atlas is decoded to linear light by textureLoad.
    let shallow = mix(vec3<f32>(0.04, 0.42, 0.51), bed * vec3<f32>(0.32, 0.68, 1.1), 0.32 * settings.floor_visibility);
    let deep = vec3<f32>(0.018, 0.125, 0.31);
    let transmission = exp(-settings.absorption * (depth * settings.depth_scale));
    var color = mix(deep, shallow, transmission);
    if settings.banded != 0u {
        let band = floor(depth * 8.0 + 0.5) / 8.0;
        let near = mix(vec3<f32>(0.027, 0.53, 0.57), vec3<f32>(0.015, 0.18, 0.52), min(2.0 * band, 1.0));
        let surface = mix(near, vec3<f32>(0.009, 0.036, 0.19), max(2.0 * band - 1.0, 0.0));
        color = mix(surface, bed * vec3<f32>(0.43, 0.84, 1.1), 0.52 * settings.floor_visibility * (1.0 - smoothstep(0.0, 0.625, band)));
    }
    let mode = settings.reflections.x;
    if mode > 0.0 {
        var reflected = vec4<f32>(0.34, 0.59, 0.79, 0.0);
        let dims = vec2<i32>(textureDimensions(reflections));
        // Bevy binds a one-pixel fallback when hardware is unavailable.
        if mode == 2.0 && dims.x > 1 {
            let cell_id = vec2<i32>(floor(world / settings.reflections.y));
            let ray = textureLoad(reflections, reflection_texel(cell_id, dims), 0);
            if any(ray.rgb > vec3<f32>(0.0)) { reflected = ray; }
            if settings.reflections.z == 1.0 { return vec4<f32>(vec3<f32>(reflected.a), 1.0); }
            if settings.reflections.z == 2.0 { return vec4<f32>(reflected.rgb, 1.0); }
        }
        let cosine = clamp(dot(-settings.incident.xyz, normal), 0.0, 1.0);
        let fresnel = 0.02 + 0.98 * pow(1.0 - cosine, 5.0);
        let weight = min(0.48, fresnel * mix(0.32, 2.0, reflected.a)) * settings.reflections.w;
        color = mix(color, reflected.rgb, weight);
    }
    let facing = max(dot(normal, settings.half_vector), 0.0);
    let specular = pow(facing, settings.exponent);
    color *= 1.0 + 1.25 * dot(normal.xy, settings.half_vector.xy);
    color = mix(color, vec3<f32>(0.79, 0.96, 1.0), settings.intensity * specular);
    if settings.glow > 0.0 && settings.intensity > 0.0 {
        // Fade out before the three-pixel taps could reach an authored bank.
        let edge = smoothstep(3.0, 7.0, distance * settings.foam.w);
        if edge > 0.0 {
            color = mix(color, vec3<f32>(0.79, 0.96, 1.0), edge * glint_glow(world, time));
        }
    }
    if art.g > 0.15 {
        color = mix(color, vec3<f32>(0.48, 0.87, 0.94), 0.045);
    } else if art.b < 0.5 {
        color *= 0.78;
    }
    return vec4<f32>(shoreline(color, world, distance, time, art.b < 0.5), 1.0);
}
