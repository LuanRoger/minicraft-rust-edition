import package::shaders::lighting::{AIR, light_texel, object_shadows, object_visibility,
    directional_visibility, gi_preview};
import package::shaders::lighting::clouds::value_noise;

// Four height slices share alpha with the mutually exclusive shadow diagnostics.
fn sun_slices(world: vec2<f32>, mapping: vec4<f32>) -> vec4<f32> {
    let block = floor(world / (2.0 * mapping.z)) * 2.0;
    let cell = vec2<i32>(block - mapping.xy / mapping.z);
    let size = vec2<i32>(textureDimensions(object_shadows));
    if any(cell < vec2(0)) || any(cell + 1 >= size) { return vec4(1.0); }
    let q = vec2(cell.x, size.y - 1 - cell.y);
    return 1.0 - vec4(textureLoad(object_shadows, q, 0).a,
        textureLoad(object_shadows, q + vec2(1,0), 0).a,
        textureLoad(object_shadows, q - vec2(0,1), 0).a,
        textureLoad(object_shadows, q + vec2(1,-1), 0).a);
}

fn mist(scene: vec3<f32>, receiver: vec3<f32>, basin: f32) -> vec3<f32> {
    let air = light_texel(AIR);
    let view = light_texel(8).y;
    let mapping = light_texel(9);
    if mapping.w != 0.0 || light_texel(6).w != 0.0 || light_texel(10).w != 0.0
            || (view != 0.0 && view < 9.0) || gi_preview() { return scene; }
    if air.x == 0.0 || receiver.z >= 16.0 {
        return select(scene, vec3(0.0), view >= 9.0);
    }
    // Only the slow density field uses the half-resolution grid. Evaluate the
    // path at the actual receiver, without resampling any silhouette or color.
    let p = (floor(receiver.xy * 0.5) * 2.0 + 1.0) / 128.0 + light_texel(AIR+1).xy;
    let coverage = value_noise(p) * 0.72 + value_noise(2.0*p + vec2(53.0,91.0)) * 0.28;
    let density = air.x * (0.12 + 0.78*basin)
        * (0.14 + 1.4*smoothstep(0.27, 0.78, coverage));
    let length_in_air = 1.0 - receiver.z / 16.0;
    let transmission = exp(-density * length_in_air);
    if view == 9.0 { return vec3(1.0 - transmission); }
    let haze = light_texel(0).rgb * vec3(0.66,0.78,0.97) + light_texel(11).rgb * 0.24;
    let sun = light_texel(2).rgb;
    var incident = vec3(0.0);
    if air.y != 0.0 && mapping.z > 0.0 {
        let visible = sun_slices(receiver.xy,mapping);
        if view == 10.0 { return vec3(dot(visible,vec4(0.25))); }
        // Front to back: each segment scatters only the remaining light.
        let cloud = directional_visibility(vec3(receiver.xy,8.0),vec2(1.0)).x;
        var t = 1.0;
        let next = exp(-density * length_in_air / 4.0);
        for (var i = 0; i < 4; i++) {
            let height = 16.0 - length_in_air * (2.0 + f32(i)*4.0);
            let slice = clamp((height-2.0) / 4.0, 0.0, 3.0);
            let light = mix(visible[u32(slice)], visible[min(3u,u32(slice)+1u)], fract(slice));
            incident += t*(1.0-next)*(haze + 0.84 * cloud*light*sun);
            t *= next;
        }
    } else {
        let geometry = object_visibility(receiver.xy,mapping).xy;
        let direct = directional_visibility(receiver,geometry).x;
        if view == 10.0 { return vec3(direct); }
        incident = (1.0-transmission) * (haze + 0.36*direct*sun);
    }
    return scene * transmission + incident;
}
