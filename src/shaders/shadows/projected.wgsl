struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) caster: vec4<f32>,
    @location(1) @interpolate(flat) segment: vec2<f32>,
    @location(2) @interpolate(flat) weight: vec2<f32>,
    @location(3) projected_uv: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) id: u32, @location(0) caster: vec4<f32>) -> Vertex {
    let moon = id >= 6u || params.sun.w == 0.0;
    let light = select(params.sun, params.moon, moon);
    let shape = params.shapes[u32(caster.z)];
    let pivot = shape.pivot_height;
    let anchor = caster.xy + (pivot.xy - 0.5) * vec2(16.,-16.);
    let horizontal = length(light.xy);
    let direction = -light.xy / max(horizontal, 0.0001);
    let raw = pivot.z * horizontal / max(light.z, 0.05);
    let reach = pivot.w * tanh(raw / pivot.w);
    let segment = select(direction * reach, vec2(0.), light.w == 0.0);
    let contact_margin = select(shape.footprint.xy,vec2(8.+shape.footprint.y),caster.z==6.);
    let margin = max(contact_margin + 2., vec2(max(20., 16. * params.options.x * max(pivot.x,1.-pivot.x)+2.)));
    let corners = array(vec2(0.,0.),vec2(1.,0.),vec2(0.,1.),vec2(0.,1.),vec2(1.,0.),vec2(1.,1.));
    let world = anchor + mix(min(vec2(0.),segment)-margin,max(vec2(0.),segment)+margin,corners[id%6u]);
    let uv = (world - vec2<f32>(params.origin_size.xy)) / (vec2<f32>(params.origin_size.zw)*params.settings.x);
    // Inverse map the connected quad in a light-relative basis. Keep a
    // finite support even when the light points along a sprite's X axis.
    let axis = select(direction, vec2(0.,1.), horizontal < 0.0001);
    let offset = world - anchor;
    let across = dot(offset,vec2(-axis.y,axis.x));
    let along = dot(offset,axis);
    let projected = pivot.xy + vec2(across/(16.*params.options.x),
        -along * (pivot.y-0.03125) / max(length(segment), 1.));
    return Vertex(vec4(uv*2.-1.,0.,1.),vec4(anchor,caster.zw),segment,
        select(vec2(light.w,0.),vec2(0.,light.w),moon), projected);
}

// Sweep only exposed faces. Adjacent rock tiles share the same edge,
// so a continuous cliff cannot acquire gaps between rounded tile shadows.
fn boundary(p:vec2<f32>, delta:vec2<f32>, edges:u32) -> f32 {
    let face = sign(delta)*8.;
    let t = (p-face)/select(delta,vec2(1.),delta==vec2(0.));
    let bits = select(vec2(1u,4u),vec2(2u,8u),delta>vec2(0.));
    let valid = ((vec2(edges) & bits)!=vec2(0u)) & (delta!=vec2(0.)) & (t>=vec2(0.)) & (t<=vec2(1.));
    return select(0.,1.,any(valid & (abs(p.yx-t*delta.yx)<=vec2(8.))));
}

@fragment
fn fragment(in:Vertex) -> @location(0) vec4<f32> {
    let cell = vec2(in.position.x,f32(params.origin_size.w)-in.position.y);
    let p = vec2<f32>(params.origin_size.xy)+cell*params.settings.x-in.caster.xy;
    let kind = u32(in.caster.z);
    let shape = params.shapes[kind];
    let foot = shape.footprint;
    let span = length(in.segment);
    let axis = in.segment/max(span,0.001);
    let along = dot(p,axis);
    var d = length(p/foot.xy);
    if kind == 6u {
        let edges = u32(in.caster.w);
        let bits = select(vec2(1u,4u),vec2(2u,8u),p>vec2(0.));
        let dist = abs(abs(p)-8.)/foot.y;
        let edge = select(vec2(2.),dist,((vec2(edges) & bits)!=vec2(0u)) & (abs(p.yx)<=vec2(8.)));
        d = min(edge.x,edge.y);
    }
    let contact = (1.-smoothstep(0.4,1.4,d))*foot.z;
    let pivot = shape.pivot_height.xy;
    let source = pivot*16. + p*vec2(1.,-1.);
    let texel = vec2<i32>(floor(source)) + 4;
    var proximity = 0.;
    if all(texel>=vec2(0)) && all(texel<vec2(24)) {
        proximity = textureLoad(masks,texel,kind,0).g * params.options.z;
    }
    var debug_value = 0.;
    let view = params.options.w;
    if view == 4. { debug_value = select(0.,1.,length(p)<=1.); }
    if view == 5. { debug_value = select(0.,1.,d<=1.); }
    let opaque = silhouette(source/16.,kind);
    let upright = clamp((pivot.y*16.-source.y)/max(pivot.y*16.-0.5,1.),0.,1.);
    let height = select(upright,sqrt(max(0.,1.-d*d)),kind==5u);
    if view == 6. { debug_value = opaque*height; }
    if view == 10. { debug_value = proximity; }
    if view == 11. { debug_value = contact; }

    let scale = vec2(1./(16.*params.options.x),(pivot.y-0.03125)/max(span,1.));
    var uv = in.projected_uv;
    // Extend the support row through the footprint. No independent base
    // ellipse: a missing alpha sample at the pivot must stay visible.
    if along >= -0.8 && along <= 0.8 { uv.y = pivot.y; }
    if kind < 3u { uv.x = pivot.x + (uv.x-pivot.x)*(1.+0.45*smoothstep(0.7,0.9,uv.y)); }
    if kind == 3u { uv.x = pivot.x + (uv.x-pivot.x)*(1.+0.25*smoothstep(0.7,0.9,uv.y)); }
    var coverage = silhouette(uv,kind);
    let penumbra = mix(params.settings.w,params.settings.z,clamp(along/shape.pivot_height.w,0.,1.));
    if penumbra > 0. && span > 0. {
        let offset = scale * penumbra * 0.65;
        coverage = 0.5*coverage + 0.125*(silhouette(uv+offset,kind)+silhouette(uv-offset,kind)
            +silhouette(uv+vec2(offset.x,-offset.y),kind)+silhouette(uv+vec2(-offset.x,offset.y),kind));
    }
    let support = silhouette(vec2(pivot.x+p.x/(16.*params.options.x),pivot.y),kind);
    let vertical = support * (1.-smoothstep(0.5,1.5,abs(p.y)));
    coverage = mix(vertical,coverage,smoothstep(0.,2.,span));
    if kind < 5u && along < -0.8 { coverage = 0.; }
    if kind == 5u {
        // A shallow dome projects to a stretched footprint, not an upright cutout.
        let q = p - in.segment * 0.5;
        let radial = q - axis * dot(q,axis) * span/(14.+span);
        coverage = 1.-smoothstep(0.86,1.04,length(radial/foot.xy));
    }
    if kind == 6u { coverage = boundary(p,in.segment,u32(in.caster.w)); }
    if view == 7. { debug_value = coverage; }
    if view == 12. {
        let edge = max(abs(source.x-8.),abs(source.y-8.));
        debug_value = select(0.,0.2,edge>=7. && edge<8.);
        if opaque > 0. && abs(source.y-pivot.y*16.) < 0.5 { debug_value = 0.5; }
        if length(p) <= 0.8 { debug_value = 1.; }
    }
    return vec4(in.weight*coverage*foot.w,min(0.35,max(contact,proximity)),debug_value);
}
