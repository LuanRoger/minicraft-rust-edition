struct Params {
    waves: array<vec4<f32>, 3>,
    motion: vec3<f32>, // time, drift rate, variation
    view: vec4<f32>, // incident direction and maximum ray distance
    origin: vec4<i32>, // first reflection cell and mask origin in tiles
    offsets: array<vec4<f32>, 2>,
    gust: vec4<f32>,
    wakes: array<vec4<f32>, 4>,
}
@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var output_image: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var<uniform> params: Params;
@group(0) @binding(3) var<storage, read> wet: array<u32>;

@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(output_image);
    if any(id.xy >= size) { return; }
    let cell = params.origin.xy + vec2<i32>(id.xy);
    let dst = reflection_texel(cell, vec2<i32>(size));
    let origin = reflection_origin(cell);
    let world = origin.xy;
    let tile = vec2<i32>(floor(world / 16.0)) - params.origin.zw;
    // The resident 5x5 chunks occupy 320 tiles per row.
    let bit = u32(tile.y * 320 + tile.x);
    if any(tile < vec2<i32>(0)) || any(tile >= vec2<i32>(320)) || (wet[bit / 32u] & (1u << (bit % 32u))) == 0u {
        textureStore(output_image, dst, vec4<f32>(0.0));
        return;
    }
    let n = surface_normal(world, params.motion.x, params.waves, params.motion.y, params.motion.z,
        params.offsets[0], params.offsets[1], params.gust, wake_slope(world, params.wakes));
    let direction = reflect(params.view.xyz, n);
    var query: ray_query;
    rayQueryInitialize(&query, scene, RayDesc(0u, 1u, 0.02, params.view.w, origin, direction));
    while rayQueryProceed(&query) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    var color = vec4<f32>(0.0);
    if hit.kind != 0u {
        let material = hit.instance_custom_data >> 20u;
        let uv = hit.barycentrics;
        let shade = 0.72 + 0.28 * uv.y;
        var tint = vec3<f32>(0.45, 0.32, 0.13);
        if material == 1u {
            tint = select(vec3<f32>(0.038, 0.20, 0.065), vec3<f32>(0.16, 0.075, 0.03), hit.primitive_index % 4u < 2u);
        }
        if material == 2u { tint = vec3<f32>(0.24, 0.23, 0.22); }
        // Positive distance lets the water shade the proxy at the hit position.
        color = vec4<f32>(tint * shade, hit.t);
    }
    textureStore(output_image, dst, color);
}
