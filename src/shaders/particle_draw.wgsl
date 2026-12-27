// First member of Bevy's ViewUniform. The same projection drives culling and drawing.
@group(0) @binding(0) var<uniform> view_clip_from_world: mat4x4<f32>;

@group(1) @binding(0) var<storage, read> particles: array<Particle>;
@group(1) @binding(1) var<storage, read> visible_indices: array<u32>;
@group(1) @binding(2) var atlas: texture_2d_array<f32>;
@group(1) @binding(3) var atlas_sampler: sampler;

@group(1) @binding(1) var<storage, read_write> compacted: array<u32>;
struct VisibilityCount {
    attempted: atomic<u32>,
    overflow: atomic<u32>,
}
@group(1) @binding(2) var<storage, read_write> counts: array<VisibilityCount, 3>;
@group(1) @binding(3) var<storage, read_write> draw_args: array<vec4<u32>, 3>;

// Three blend batches share the mask atlas.
const CUTOUT = 0u;
const TRANSLUCENT = 1u;
const ADDITIVE = 2u;
const STYLE_COUNT = 3u;
override STYLE: u32 = CUTOUT;
struct Visual {
    size: vec4<f32>,
    opacity: vec4<f32>,
    mode: vec4<f32>,
    streaks: u32,
    impacts: u32,
}
@group(2) @binding(5) var<uniform> visual: Visual;
const OPACITY = array(1.0, 0.45, 0.35);

@group(2) @binding(2) var lights: texture_2d<f32>;
@group(2) @binding(3) var object_shadows: texture_2d<f32>;
@group(2) @binding(4) var transport: texture_2d<f32>;

fn style_of(slot: u32, count: u32) -> u32 {
    let half_pool = count / 2u;
    if slot < half_pool {
        return CUTOUT;
    }
    return TRANSLUCENT + (slot - half_pool) % 2u;
}

fn projected_center(particle: Particle) -> vec2<f32> {
    let center = particle.position + vec2(0.0, max(0.0, particle.height));
    // Anchor the sample grid to the world; the comparison keeps the
    // continuous center and rotates the geometry itself.
    return select(round(center), center, visual.mode.x != 0.0);
}

fn particle_clip_center(particle: Particle) -> vec4<f32> {
    // Cull from the continuous center and account for at most half a pixel
    // of snapping in each axis. This pass doesn't depend on presentation mode.
    let center = particle.position + vec2(0.0, max(0.0, particle.height));
    return view_clip_from_world * vec4(center, 1.0, 1.0);
}

fn in_view(clip: vec4<f32>, size: f32) -> bool {
    // Circumscribed radius covers all rotations without reading the angle.
    let radius = size * 1.41421356 + 0.7071068;
    let projected_x = vec2(view_clip_from_world[0].x, view_clip_from_world[1].x);
    let projected_y = vec2(view_clip_from_world[0].y, view_clip_from_world[1].y);
    let margin = radius * vec2(length(projected_x), length(projected_y));
    return clip.w > 0.0 && all(abs(clip.xy) <= vec2(clip.w) + margin)
        && clip.z >= 0.0 && clip.z <= clip.w;
}

@compute @workgroup_size(64)
fn compact(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let slot = invocation.x;
    let count = arrayLength(&particles);
    if slot >= count || particles[slot].lifetime <= 0.0 {
        return;
    }
    let particle = particles[slot];
    if !in_view(particle_clip_center(particle), particle.size) {
        return;
    }
    let style = style_of(slot, count);
    let limit = arrayLength(&compacted) / STYLE_COUNT;
    let index = atomicAdd(&counts[style].attempted, 1u);
    if index < limit {
        compacted[style * limit + index] = slot;
    } else {
        atomicAdd(&counts[style].overflow, 1u);
    }
}

@compute @workgroup_size(3)
fn finalize(@builtin(local_invocation_id) invocation: vec3<u32>) {
    let style = invocation.x;
    let limit = arrayLength(&compacted) / STYLE_COUNT;
    draw_args[style] = vec4(6u, min(atomicLoad(&counts[style].attempted), limit), 0u, 0u);
}

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) projected: vec2<f32>,
    @location(3) @interpolate(flat) receiver: vec3<f32>,
    @location(4) @interpolate(flat) pulse: f32,
    @location(5) @interpolate(flat) layer: u32,
}

const CORNERS = array(
    vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
    vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
);

fn sprite_vertex(vertex: u32, particle: Particle) -> VertexOut {
    let corner = CORNERS[vertex];
    var angle = 0.0;
    var layer = STYLE;
    var tint = particle.color;
    var shutter = 1.0;
    var tail = vec2(0.0);
    var effect = STYLE;
    if STYLE == CUTOUT {
        angle = particle.rotation;
        if (particle.seed & 1u) != 0u { layer = 3u; }
    } else if STYLE == TRANSLUCENT && particle.size == RAIN_SIZE {
        if visual.streaks == 0u { tint.a = 0.0; }
        effect = 3u;
        let motion = particle.velocity + vec2(0.0, particle.vertical_velocity);
        // A fixed 31 ms shutter trails the simulated tip. Reserve the long
        // mask for the sparse foreground band.
        let foreground = (particle.seed & 15u) == 0u;
        shutter = clamp(length(motion) * 0.031 / 5.0, 0.8, 1.3);
        tail = round(-motion * (0.0155 * visual.size.w));
        tint.a *= select(0.85, 1.18, foreground);
        let increment = 0.1308997;
        angle = round(atan2(motion.x, -motion.y) / increment) * increment;
        layer = select(5u, 4u, foreground);
    } else if STYLE == TRANSLUCENT && particle.size == SPLASH_SIZE {
        if visual.impacts == 0u { tint.a = 0.0; }
        effect = 3u;
        tint.a *= 1.0 - smoothstep(0.0, particle.lifetime, particle.age);
    } else if STYLE == TRANSLUCENT {
        tint.a *= smoothstep(0.0, 0.85, particle.age)
            * smoothstep(0.0, 1.25, particle.lifetime - particle.age);
    }
    if visual.mode.y > 0.0 && STYLE == CUTOUT {
        let rate = visual.mode.y;
        let phase = f32(particle.seed & 255u) / 256.0;
        let lag = min(particle.age, fract(particle.age * rate + phase) / rate);
        angle -= particle.angular_velocity * lag;
    }
    let smooth_presentation = visual.mode.x != 0.0;
    if !smooth_presentation && STYLE == CUTOUT {
        let increment = 6.283185307 / 8.0;
        angle = round(angle / increment) * increment;
    }
    let c = cos(angle);
    let s = sin(angle);
    let rotation = mat2x2(vec2(c, s), vec2(-s, c));
    tint.a *= visual.opacity[effect];
    let radius = particle.size * visual.size[effect] * 0.5;
    // Keep the raster square fixed on the pixel grid in snapped mode.
    // Rotate the lookup inside it, using transparent padding outside the mask.
    let offset = select(corner * 1.41421356, rotation * corner, smooth_presentation);
    var sample = select(transpose(rotation) * offset, corner, smooth_presentation) / vec2(1.0, shutter);
    if !smooth_presentation && effect == 3u && particle.size == RAIN_SIZE {
        // Stagger the pixel at which each one-pixel streak steps sideways.
        // Otherwise a four-pixel streak loses all lean below about 14°.
        sample.x += (f32(particle.seed & 255u) / 255.0 - 0.5) * 0.225;
    }
    let projected = projected_center(particle) + tail + offset * radius;
    let clip = view_clip_from_world * vec4(projected, 1.0, 1.0);
    return VertexOut(clip, sample * vec2(0.5, -0.5) + 0.5, tint,
        projected, vec3(particle.position, max(0.0, particle.height)), firefly_pulse(particle), layer);
}

@vertex
fn vertex_indirect(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VertexOut {
    let limit = arrayLength(&visible_indices) / STYLE_COUNT;
    let particle = particles[visible_indices[STYLE * limit + index]];
    return sprite_vertex(vertex, particle);
}

@vertex
fn vertex_direct(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VertexOut {
    let clipped = VertexOut(vec4(2.0, 2.0, 0.0, 1.0), vec2(0.0), vec4(0.0), vec2(0.0), vec3(0.0), 0.0, 0u);
    var slot = index;
    if STYLE != CUTOUT {
        slot = arrayLength(&particles) / 2u + 2u * index + STYLE - TRANSLUCENT;
    }
    if particles[slot].lifetime <= 0.0 {
        return clipped;
    }
    let particle = particles[slot];
    let center = particle_clip_center(particle);
    if !in_view(center, particle.size) {
        return clipped;
    }
    return sprite_vertex(vertex, particle);
}

@fragment
fn fragment_particle(vertex: VertexOut) -> @location(0) vec4<f32> {
    if light_texel(8).y >= 5.0 { discard; }
    if vertex.color.a <= 0.0 { discard; }
    if STYLE == CUTOUT && vertex.color.a < 1.0 {
        let pixel = vec2<u32>(vertex.position.xy) % 2u;
        let threshold = f32(array(0u, 2u, 3u, 1u)[pixel.y * 2u + pixel.x]) * 0.25;
        if vertex.color.a <= threshold { discard; }
    }
    let coverage = textureSample(atlas, atlas_sampler, vertex.uv, i32(vertex.layer)).r;
    let foot = select(vertex.receiver.y, vertex.projected.y, vertex.layer == 5u);
    if coverage < 0.5 || any(vertex.uv < vec2(0.0)) || any(vertex.uv >= vec2(1.0))
        || sprite_occludes(vertex.projected, foot, vertex.receiver.z) {
        discard;
    }
    var rgb = vertex.color.rgb;
    let alpha = coverage * vertex.color.a * OPACITY[STYLE];
    if visual.mode.z == 0.0 {
        if STYLE == ADDITIVE {
            if light_texel(LOCAL_HEADER).y == 0.0 { discard; }
            // The HDR contribution peaks at 1.82 after additive blending.
            rgb *= 5.2 * vertex.pulse * visual.mode.w;
        } else {
            let above_ground = smoothstep(0.0, 44.0, vertex.receiver.z);
            rgb = shade_with_visibility(rgb, vec3(0.0, 0.0, 1.0), vertex.receiver,
                vec3(0.0), vec3(0.0), above_ground);
        }
    }
    return vec4(rgb, alpha);
}
