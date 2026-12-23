// Phase 0 markers at the world origin. Integer edges align to the terrain
// camera's even-sized target and rounded world transform.
fn marker(index: u32) -> vec2<f32> {
    return vec2<f32>(f32(index) * 24.0 - 36.0, select(-8.0, 8.0, index % 2u == 0u));
}

@group(0) @binding(0) var<storage, read_write> written: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> args: vec4<u32>;

@compute @workgroup_size(4)
fn compute_direct(@builtin(global_invocation_id) invocation: vec3<u32>) {
    written[invocation.x] = marker(invocation.x);
}

@compute @workgroup_size(4)
fn compute_indirect(@builtin(global_invocation_id) invocation: vec3<u32>) {
    written[invocation.x] = marker(invocation.x);
    if invocation.x == 0u {
        args = vec4<u32>(6u, arrayLength(&written), 0u, 0u);
    }
}

// The first member of Bevy's pinned ViewUniform layout.
@group(0) @binding(0) var<uniform> clip_from_world: mat4x4<f32>;
@group(0) @binding(1) var<storage, read> positions: array<vec2<f32>>;

fn quad(vertex: u32, center: vec2<f32>, half_size: f32) -> vec4<f32> {
    let corners = array(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let clip = clip_from_world * vec4(center + corners[vertex] * half_size, 0.0, 1.0);
    return vec4(clip.xy, 0.0, clip.w);
}

@vertex
fn vertex_gpu(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> @builtin(position) vec4<f32> {
    return quad(vertex, positions[index], 2.0);
}

@vertex
fn vertex_fixed(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> @builtin(position) vec4<f32> {
    return quad(vertex, marker(index), 2.0);
}

@fragment
fn fragment() -> @location(0) vec4<f32> {
    return vec4(1.0, 0.0, 1.0, 1.0);
}
