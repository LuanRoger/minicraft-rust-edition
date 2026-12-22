struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) caster: vec4<f32>,
    @location(1) @interpolate(flat) segment: vec2<f32>,
    @location(2) @interpolate(flat) weight: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) id: u32, @location(0) caster: vec4<f32>) -> Vertex {
    let moon = id >= 6u || params.sun.w == 0.0;
    let light = select(params.sun, params.moon, moon);
    let shape = params.shapes[u32(caster.z)];
    let pivot = shape.pivot_height;
    let legacy = params.tuning.x == 3.0;
    let contact_only = params.tuning.x != 1.0 && !legacy;
    var anchor = caster.xy + (pivot.xy - 0.5) * vec2(16.,-16.);
    let horizontal = length(light.xy);
    let direction = -light.xy / max(horizontal, 0.0001);
    let raw = pivot.z * horizontal / max(light.z, 0.05);
    var reach = pivot.w * tanh(raw / pivot.w);
    if legacy {
        anchor = caster.xy;
        reach = min(192.0, select(44.,19.,caster.z >= 5.) * horizontal / max(light.z,0.001));
    }
    let segment = select(direction * reach, vec2(0.), contact_only || light.w == 0.0);
    let contact_margin = select(shape.footprint.xy,vec2(8.+shape.footprint.y),caster.z==6.);
    let margin = select(max(contact_margin, vec2(max(11., 16. * params.options.x * max(pivot.x,1.-pivot.x)+2.))),contact_margin,contact_only);
    let corners = array(vec2(0.,0.),vec2(1.,0.),vec2(0.,1.),vec2(0.,1.),vec2(1.,0.),vec2(1.,1.));
    let world = anchor + mix(min(vec2(0.),segment)-margin,max(vec2(0.),segment)+margin,corners[id%6u]);
    let uv = (world - vec2<f32>(params.origin_size.xy)) / (vec2<f32>(params.origin_size.zw)*params.settings.x);
    return Vertex(vec4(uv*2.-1.,0.,1.),vec4(anchor,caster.zw),segment,
        select(vec2(light.w,0.),vec2(0.,light.w),moon));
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
    if params.tuning.x == 3.0 {
        let d = length(p-axis*clamp(along,select(0.,0.35*span,kind<4u),span));
        let r = select(7.,7.5,kind>=5u);
        return vec4(in.weight*(1.-smoothstep(r-3.,r+3.,d)),0.,0.) * select(1.,0.,kind==4u);
    }
    var d = length(p/foot.xy);
    if kind == 6u {
        let edges = u32(in.caster.w);
        let bits = select(vec2(1u,4u),vec2(2u,8u),p>vec2(0.));
        let dist = abs(abs(p)-8.)/foot.y;
        let edge = select(vec2(2.),dist,((vec2(edges) & bits)!=vec2(0u)) & (abs(p.yx)<=vec2(8.)));
        d = min(edge.x,edge.y);
    }
    let contact = (1.-smoothstep(0.25,1.,d))*foot.z;
    var debug_value = 0.;
    let view = params.options.w;
    if view == 4. { debug_value = select(0.,1.,length(p)<=1.); }
    if view == 5. { debug_value = select(0.,1.,d<=1.); }
    if view == 6. { debug_value = select(0.,shape.pivot_height.z/20.,d<=1.); }
    if params.tuning.x != 1. { return vec4(0.,0.,contact,debug_value); }

    let pivot = shape.pivot_height.xy;
    let across = dot(p,vec2(-axis.y,axis.x));
    let scale = vec2(1./(16.*params.options.x),pivot.y/max(span,0.001));
    let uv = pivot + vec2(across,-along)*scale;
    var coverage = silhouette(uv,kind);
    let penumbra = mix(params.settings.w,params.settings.z,clamp(along/shape.pivot_height.w,0.,1.));
    if penumbra > 0. && span > 0. {
        let offset = scale * penumbra * 0.65;
        coverage = 0.5*coverage + 0.125*(silhouette(uv+offset,kind)+silhouette(uv-offset,kind)
            +silhouette(uv+vec2(offset.x,-offset.y),kind)+silhouette(uv+vec2(-offset.x,offset.y),kind));
    }
    let base = 1.-smoothstep(0.65,1.,d);
    coverage = max(base,coverage*smoothstep(0.,foot.y,span));
    if kind == 6u { coverage = boundary(p,in.segment,u32(in.caster.w)); }
    if view == 7. { debug_value = coverage; }
    return vec4(in.weight*coverage*foot.w,contact,debug_value);
}
