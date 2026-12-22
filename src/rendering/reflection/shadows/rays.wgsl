@group(0) @binding(1) var scene: acceleration_structure;
@group(0) @binding(2) var output_image: texture_storage_2d<rgba8unorm, write>;

fn occlusion(world: vec2<f32>, light: vec4<f32>) -> vec2<f32> {
    if light.w == 0.0 { return vec2(0.); }
    let horizontal = length(light.xy);
    let distance = min(params.settings.y / max(horizontal, 0.001), 80.0 / max(light.z, 0.001));
    let bias = params.options.z;
    var query: ray_query;
    rayQueryInitialize(&query, scene, RayDesc(0u, 2u, bias, distance, vec3<f32>(world, bias), light.xyz));
    while rayQueryProceed(&query) {
        let candidate = rayQueryGetCandidateIntersection(&query);
        let b = candidate.barycentrics;
        let uv = select(vec2(b.x+b.y,b.y),vec2(b.x,b.x+b.y),candidate.primitive_index%2u==1u);
        if silhouette(uv,candidate.instance_custom_data & 7u)>0. {
            rayQueryConfirmIntersection(&query);
        }
    }
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == 0u { return vec2(0.); }
    let kind = hit.instance_custom_data & 7u;
    let shape = params.shapes[kind];
    let reach = shape.pivot_height.w;
    let fade = 1.-smoothstep(0.75*reach,reach,hit.t*horizontal);
    let legacy = params.tuning.x == 2.;
    return vec2(light.w*select(shape.footprint.w*fade,1.,legacy),1.);
}

@compute @workgroup_size(8,8)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<u32>(params.origin_size.zw);
    if any(id.xy >= size) { return; }
    let cell = vec2<f32>(f32(id.x), f32(size.y - 1u - id.y));
    let world = vec2<f32>(params.origin_size.xy) + (cell + 0.5) * params.settings.x;
    let sun = occlusion(world,params.sun);
    let moon = occlusion(world,params.moon);
    var debug_value = max(sun.y,moon.y);
    if params.options.w == 10. {
        debug_value = occlusion(world,vec4(0.2,0.3,0.9327,1.)).y;
    }
    textureStore(output_image, id.xy, vec4(sun.x,moon.x,0.,select(0.,debug_value,params.options.w>=10.)));
}
