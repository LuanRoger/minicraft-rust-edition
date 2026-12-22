enable wgpu_ray_query;

@group(0) @binding(0) var scene: acceleration_structure;
struct TraceResult {
    color: u32,
    distance: u32,
    object_id: u32,
}

@group(0) @binding(1) var<storage, read_write> result: array<TraceResult, 2>;

@compute @workgroup_size(1)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    // The second ray starts outside the triangle's footprint.
    let origin = vec3<f32>(4.0 * f32(id.x), 0.0, 0.0);
    var query: ray_query;
    rayQueryInitialize(&query, scene, RayDesc(0u, 0xffu, 0.001, 10.0, origin, vec3<f32>(0.0, 0.0, 1.0)));
    while rayQueryProceed(&query) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == 0u {
        result[id.x] = TraceResult(0x0000ffu, 0u, 0xffffffffu);
    } else {
        result[id.x] = TraceResult(0xff0000u, bitcast<u32>(hit.t), hit.instance_custom_data);
    }
}
