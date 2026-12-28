import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::shaders::lighting::soil::shade_soil;
import package::shaders::lighting::mist::mist;
import package::shaders::lighting::{shade_diffuse, reflected_sky, reflection_hit, light_texel, shadow_view,
    directional, directional_visibility, object_visibility, local_irradiance, local_emission, reflected_emitters,
    gi_preview, indirect_light, AIR, WAKES};
import bevy_sprite_render::mesh2d::view_bindings::globals;
import package::shaders::water::waves::{flow, surface_normal, wake_slope, reflection_texel, reflection_origin, REFLECTION_CELL_SIZE};
import package::shaders::lighting::clouds::lattice_value;

struct Surface {
    ripple_strength: f32,
    atlas_offset: f32,
    waves: array<vec4<f32>, 3>,
    glint_cosines: vec2<f32>,
    intensity: f32,
    frame_rate: f32,
    sand_layer: u32,
    extra_frames: u32,
    foam: vec4<f32>,
    coast: vec4<f32>,
    absorption: vec3<f32>,
    depth_scale: f32,
    clock: vec2<f32>,
    drift: f32,
    variation: f32,
    view: u32,
    optics: vec4<f32>,
    floor_visibility: f32,
    reflections: vec3<f32>,
    incident: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var field: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var depth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tiles: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var atlas: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> settings: Surface;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var floor_scene: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var reflections: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(10) var rain_ripples: texture_2d<f32>;

fn rain_slope(world: vec2<f32>) -> vec2<f32> {
    if settings.ripple_strength <= 0.0 || textureDimensions(rain_ripples).x != 160u {
        return vec2(0.0);
    }
    let first = vec2<i32>(floor((world - 15.0) / 32.0));
    let last = vec2<i32>(floor((world + 15.0) / 32.0));
    var slope = vec2(0.0);
    for (var y = first.y; y <= last.y; y++) {
        for (var x = first.x; x <= last.x; x++) {
            let cell = (vec2(x, y) % 160 + 160) % 160;
            let ripple = textureLoad(rain_ripples, cell, 0);
            let delta = world - ripple.xy;
            let radius = length(delta);
            if ripple.z <= 0.0 || radius >= 15.0 { continue; }
            let phase = radius - 20.0 * ripple.w;
            let envelope = (1.0 - smoothstep(0.0, 3.0, abs(phase)))
                * smoothstep(0.0, 0.045, ripple.w) * (1.0 - smoothstep(12.0, 15.0, radius));
            slope += delta / max(radius, 0.5) * sin(phase * 2.2)
                * envelope * exp(-3.6 * ripple.w) * ripple.z * 0.14;
        }
    }
    return clamp(slope * settings.ripple_strength, vec2(-0.14), vec2(0.14));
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

fn shoreline(world: vec2<f32>, distance: f32, time: f32, rim: bool) -> f32 {
    let reach = settings.coast.x;
    if max(settings.foam.y, settings.coast.y) == 0.0 || distance >= max(reach, 1.0) { return 0.0; }
    let t = time * settings.foam.z;
    let grain = noise(vec2<f32>(vec2<i32>(floor(world)) & vec2<i32>(1023)));
    let variation = sin(dot(world, vec2<f32>(0.094, 0.133)) + light_texel(105).w + 6.2831853 * t);
    var wave = 0.0;
    if settings.coast.y > 0.0 && distance < reach {
        // Increasing time moves a constant phase toward smaller shore distances.
        let phase = distance * 0.96 + t + 0.065 * variation;
        let crest = abs(fract(phase) - 0.5);
        let falloff = 1.0 - smoothstep(0.0, reach, distance);
        // Break long contour lines into shorter crests along the bank.
        let coverage = smoothstep(0.04, 0.64, flow(world / 20.0 + vec2<f32>(variation * 0.25, 0.0)).x);
        wave = (1.0 - smoothstep(0.022, 0.105, crest)) * falloff * coverage;
    }
    let pulse = sin(6.2831853 * (t + 0.065 * variation));
    let width = settings.foam.x * (0.87 + 0.31 * pulse + 0.19 * variation);
    // The authored border cuts into the tile; start foam on its wet rim.
    let pixels = select(max(distance * settings.foam.w - 1.5, 0.0), 0.0, rim);
    let foam = 1.0 - smoothstep(width - 0.5, width + 0.5, pixels + grain * 1.5);
    let amount = max(settings.foam.y * foam * (0.6 + 0.4 * grain),
                     settings.coast.y * wave * (0.65 + 0.35 * grain));
    return round(amount * 16.0) / 16.0;
}

fn glint(ray: vec3<f32>, index: i32, visibility: f32) -> vec3<f32> {
    let direction = light_texel(index).xyz;
    let alignment = dot(ray, direction);
    let lobe = smoothstep(settings.glint_cosines.x, settings.glint_cosines.y, alignment);
    return light_texel(index + 1).rgb * (lobe * visibility * max(direction.z, 0.0));
}

// Keep each flash centered on one world texel as it waxes and wanes.
// The 64-cell period divides the streaming rebase.
fn sparkle(world: vec2<f32>, time: f32) -> f32 {
    let pixel = vec2<i32>(floor(world));
    let cell = (pixel >> vec2(4u)) & vec2(63);
    let jitter = vec2(lattice_value(cell), lattice_value(cell + vec2(64,0)));
    let offset = vec2<i32>(jitter * 12.0) + vec2(2);
    let d = abs((pixel & vec2(15)) - offset);
    if d.x + d.y > 1 { return 0.0; }
    let speed = 0.24 + 0.03 * floor(8.0 * jitter.x);
    let pulse = cos(6.2831853 * (time*speed + lattice_value(cell + vec2(0,64))));
    let flash = smoothstep(0.962, 1.0, pulse);
    return select(flash * flash * 0.50, flash * 2.1, d.x + d.y == 0);
}

// At low sun angles an orthographic view misses the solar disc. Pick out
// sun-facing crests using the same wave normals as the reflected sky.
fn grazing_glint(world: vec2<f32>, normal: vec3<f32>, visibility: f32, time: f32) -> vec3<f32> {
    let sun = light_texel(1).xyz;
    let low = smoothstep(0.01,0.13,sun.z) * (1.0-smoothstep(0.18,0.54,sun.z));
    if low * visibility <= 0.001 { return vec3(0.0); }
    let facing = dot(normal.xy,sun.xy);
    // Short, broken one-pixel crests inside larger wave faces.
    let crest = smoothstep(0.053,0.116,facing);
    let cell = vec2<i32>(floor(world / vec2(8.,1.))) & vec2(127,1023);
    let phase = noise(vec2<f32>(cell));
    let flash = smoothstep(0.74,0.98,cos(6.2831853 * (phase + time*0.625)));
    let streak = flash * smoothstep(0.064,0.093,facing);
    return light_texel(2).rgb * vec3(1.5,1.6,0.52) * (low * visibility * (0.56*crest + 3.9*streak));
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
    let p = (world + light_texel(AIR+1).zw) / 15.0 + vec2<f32>(sin(angle), cos(angle)) * 0.65;
    let pattern = flow(p) + 0.42 * flow(p.yx * 1.8 - vec2<f32>(cos(angle), sin(angle)));
    let ridge = 1.0 - smoothstep(0.0, 0.16, min(abs(pattern.x), abs(pattern.y)));
    return settings.optics.z * ridge * (1.0 - smoothstep(0.08, 0.68, depth));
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
    let time = (globals.time * settings.clock.x + settings.clock.y) % 3600.0;
    let tile = textureLoad(tiles, q, 0);
    var layer = tile.r;
    if layer < 4u {
        let atlas_time = (globals.time + settings.atlas_offset) % 3600.0;
        let frame = u32(atlas_time * settings.frame_rate) % 8u;
        if frame > 0u {
            layer += settings.extra_frames + (frame - 1u) * 4u;
        }
    }
    let piece = textureDimensions(atlas);
    let pixel = min(vec2<u32>(input.uv * vec2<f32>(grid * piece)), grid * piece - 1u) % piece;
    let art = textureLoad(atlas, pixel, layer, 0);
    let world = floor(input.world_position.xy) + 0.5;
    if gi_preview() { return vec4<f32>(indirect_light(world), 1.0); }
    if light_texel(10).w == 2.0 { return vec4<f32>(local_emission(world), 1.0); }
    if art.a == 0.0 {
        let diagnostic_view = light_texel(6).w != 0.0 || shadow_view() != 0.0 || light_texel(10).w != 0.0;
        let emission = select(local_emission(world), vec3<f32>(0.0), diagnostic_view);
        let id = select(3u, 4u, layer >= 64u);
        let dry = shade_soil(art.rgb, vec3(0.0,0.0,1.0), vec3(world,0.0), emission, id, 0u);
        return vec4<f32>(mist(dry,vec3(world,0.0),1.0), 1.0);
    }
    let view = light_texel(8).y;
    if view == 5.0 || view == 6.0 { return vec4(0.0,0.0,0.0,1.0); }
    if view == 7.0 {
        return vec4(select(vec3(0.03,0.10,0.32),vec3(0.06,0.4,0.8), (tile.b & 255u) == 2u),1.0);
    }
    if settings.view == 1u { return vec4<f32>(1.0); }

    let fields = textureSampleLevel(field, depth_sampler, (tile_pos + 1.0) / vec2<f32>(size), 0.0);
    let depth = fields.g;
    let distance = shore_distance(fract(tile_pos), u32(round(masks.a * 255.0)), fields.b * settings.coast.z);
    if settings.view == 2u { return vec4<f32>(vec3<f32>(depth), 1.0); }
    if settings.view == 3u { return vec4<f32>(vec3<f32>(distance / settings.coast.z), 1.0); }
    let sand = settings.sand_layer + q.x % 2u + 2u * (1u - q.y % 2u);
    let wakes = array<vec4<f32>, 4>(light_texel(WAKES), light_texel(WAKES+1), light_texel(WAKES+2), light_texel(WAKES+3));
    let wake = wake_slope(world, wakes);
    let waves = surface_normal(world, time, settings.waves, settings.drift, settings.variation,
        light_texel(105), light_texel(106), light_texel(107), wake);
    let slope = rain_slope(world);
    if view == 8.0 {
        return vec4(abs(slope) * 8.0, length(slope) * 4.0, 1.0);
    }
    let rain = light_texel(104).x;
    let normal = normalize(waves + vec3(waves.xy * (0.22 * rain) + slope, 0.0));
    if light_texel(10).w == 1.0 {
        return vec4<f32>(local_irradiance(vec3<f32>(world, 0.0), normal), 1.0);
    }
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
    if light_texel(6).w != 0.0 || shadow_view() != 0.0 {
        return vec4<f32>(shade_diffuse(vec3<f32>(1.0), vec2<f32>(0.0), world), 1.0);
    }
    let geometry = object_visibility(world, light_texel(9)).rgb;
    let visibility = directional_visibility(vec3<f32>(world, 0.0), geometry.xy);
    let up = vec3<f32>(0.0, 0.0, 1.0);
    let ambient = light_texel(0).rgb * geometry.z + local_irradiance(vec3<f32>(world, 0.0), normal)
        + indirect_light(world);
    let sunlight = visibility.x * directional(up, 1);
    let moonlight = visibility.y * directional(up, 3);
    let flat_light = ambient + sunlight + moonlight;
    let surface_light = ambient + visibility.x * directional(normal, 1)
        + visibility.y * directional(normal, 3);

    // The floor target contains unlit sand. Light it at the accepted
    // refracted texel before transmitting it through the water.
    let bed_weight = 0.18 * settings.floor_visibility;
    var lit_bed = vec3<f32>(0.0);
    if bed_weight > 0.0 {
        lit_bed = shade_diffuse(bed, vec2<f32>(0.0), bed_world);
        if settings.optics.z > 0.0 && depth < 0.68 {
            lit_bed += bed * sunlight * caustic_light(bed_world, time, depth);
        }
    }
    let shallow = mix(vec3(0.008, 0.52, 0.52) * surface_light,
        lit_bed * vec3(0.12, 0.79, 1.1), bed_weight);
    let deep = vec3(0.001, 0.10, 0.215);
    let transmission = exp(-settings.absorption * (1.25 * depth * settings.depth_scale));
    var color = mix(deep * surface_light, shallow, transmission);
    color += moonlight * vec3(0.0, 0.09, 0.28) * transmission;
    if art.g > 0.15 {
        color = mix(color, vec3<f32>(0.26, 0.82, 0.94) * flat_light, 0.024);
    } else if art.b < 0.5 {
        color *= 0.78;
    }
    let foam = shoreline(world, distance, time, art.b < 0.5);
    // Even under an overcast sky, opposing sides of an impact catch
    // different light. Use only the steep part of the existing wavelet.
    let crest = dot(slope + wake * 0.52, vec2(0.38, 0.92));
    color *= 1.0 - 0.24 * smoothstep(0.018, 0.075, -crest);
    color += vec3(0.42, 0.75, 0.92) * flat_light * (0.22 * smoothstep(0.015, 0.075, crest));
    let lit_surface = mix(color, vec3<f32>(0.79, 0.98, 0.94) * flat_light, foam);
    let ray = reflect(settings.incident.xyz, normal);
    let flash = sparkle(world, time) * (sunlight * vec3(0.82, 1.36, 2.6) + moonlight * 2.8);
    let highlights = min(vec3(1.6), settings.intensity * (1.0 - 0.78 * rain)
        * (glint(ray, 1, visibility.x) + glint(ray, 3, visibility.y)
            + 0.52 * grazing_glint(world, normal, visibility.x, time) + 12.5 * flash));
    let mode = settings.reflections.x;
    var reflection = vec3<f32>(0.0);
    var reflection_weight = 0.0;
    if mode > 0.0 {
        let dims = vec2<i32>(textureDimensions(reflections));
        var hit = false;
        var limit = settings.incident.w;
        // Bevy binds a one-pixel fallback when hardware is unavailable.
        if mode == 2.0 && dims.x > 1 {
            let cell_id = vec2<i32>(floor(world / REFLECTION_CELL_SIZE));
            let sample = textureLoad(reflections, reflection_texel(cell_id, dims), 0);
            hit = sample.a > 0.0;
            if settings.reflections.y == 1.0 { return vec4<f32>(vec3<f32>(f32(hit)), 1.0); }
            if hit {
                limit = sample.a;
                let origin = reflection_origin(cell_id);
                let hit_normal = surface_normal(origin.xy, time, settings.waves, settings.drift, settings.variation,
                    light_texel(105), light_texel(106), light_texel(107), wake_slope(origin.xy, wakes));
                let hit_ray = reflect(settings.incident.xyz, hit_normal);
                reflection = reflection_hit(sample.rgb, origin + hit_ray * sample.a);
            }
        }
        if !hit { reflection = reflected_sky(world, ray); }
        reflection += reflected_emitters(vec3<f32>(world, 0.0), ray, limit);
        if mode == 2.0 && dims.x > 1 && settings.reflections.y == 2.0 {
            return vec4<f32>(reflection, 1.0);
        }
        let cosine = clamp(dot(-settings.incident.xyz, normal), 0.0, 1.0);
        let fresnel = 0.02 + 0.98 * pow(1.0 - cosine, 5.0);
        reflection_weight = min(0.48, fresnel * select(0.11, 2.0, hit)) * settings.reflections.z * (1.0 - 0.56*rain);
    }
    let lit = mix(lit_surface, reflection, reflection_weight) + highlights * (1.0 - foam) + local_emission(world);
    return vec4<f32>(mist(lit, vec3(world,0.0), 1.0-0.44*smoothstep(0.0,3.0,distance)), 1.0);
}
