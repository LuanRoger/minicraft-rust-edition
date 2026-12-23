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

// One layer per demo style. The second emitter alternates between dust and sparks.
const CUTOUT = 0u;
const TRANSLUCENT = 1u;
const ADDITIVE = 2u;
const STYLE_COUNT = 3u;
override STYLE: u32 = CUTOUT;
const OPACITY = array(1.0, 0.45, 0.35);

fn style_of(slot: u32, count: u32) -> u32 {
    let half_pool = count / 2u;
    if slot < half_pool {
        return CUTOUT;
    }
    return TRANSLUCENT + (slot - half_pool) % 2u;
}

fn particle_clip_center(particle: Particle) -> vec4<f32> {
    let center = round(particle.position + vec2(0.0, max(0.0, particle.height)));
    // Bevy render layer above the flat terrain/water mesh. Physical height is
    // independent of this value; sprite height/occlusion is a later phase.
    return view_clip_from_world * vec4(center, 1.0, 1.0);
}

fn in_view(clip: vec4<f32>, size: f32) -> bool {
    // Circumscribed radius covers all rotations without reading the angle.
    let radius = size * 0.7071068;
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
}

const CORNERS = array(
    vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
    vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
);

fn sprite_vertex(vertex: u32, particle: Particle, center: vec4<f32>) -> VertexOut {
    let corner = CORNERS[vertex];
    let c = cos(particle.rotation);
    let s = sin(particle.rotation);
    let world_offset = mat2x2(vec2(c, s), vec2(-s, c)) * corner * (particle.size * 0.5);
    let clip = center + view_clip_from_world * vec4(world_offset, 0.0, 0.0);
    return VertexOut(clip, corner * vec2(0.5, -0.5) + 0.5, particle.color);
}

@vertex
fn vertex_indirect(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VertexOut {
    let limit = arrayLength(&visible_indices) / STYLE_COUNT;
    let particle = particles[visible_indices[STYLE * limit + index]];
    return sprite_vertex(vertex, particle, particle_clip_center(particle));
}

@vertex
fn vertex_direct(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VertexOut {
    let clipped = VertexOut(vec4(2.0, 2.0, 0.0, 1.0), vec2(0.0), vec4(0.0));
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
    return sprite_vertex(vertex, particle, center);
}

@fragment
fn fragment_particle(vertex: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(atlas, atlas_sampler, vertex.uv, i32(STYLE)).r;
    if STYLE == CUTOUT && coverage < 0.5 {
        discard;
    }
    return vec4(vertex.color.rgb, coverage * vertex.color.a * OPACITY[STYLE]);
}
