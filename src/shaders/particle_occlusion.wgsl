@group(2) @binding(0) var<storage, read> occluder_pages: array<u32>;
@group(2) @binding(1) var terrain_relief: texture_2d_array<f32>;

const QUADRANTS = 128;
const PIECE = 8;
const CHUNK_PIXELS = QUADRANTS * PIECE;
const PAGE_SPAN = 5;

fn floor_div(value: vec2<i32>, stride: i32) -> vec2<i32> {
    let negative = select(vec2(0), vec2(stride - 1), value < vec2(0));
    return (value - negative) / stride;
}

fn sprite_occludes(projected: vec2<f32>, ground_y: f32, height: f32) -> bool {
    let pixel = vec2<i32>(floor(projected));
    let chunk = floor_div(pixel, CHUNK_PIXELS);
    let ring = chunk - floor_div(chunk, PAGE_SPAN) * PAGE_SPAN;
    let page = (ring.y * PAGE_SPAN + ring.x) * (2 + QUADRANTS * QUADRANTS);
    if occluder_pages[page] != bitcast<u32>(chunk.x)
        || occluder_pages[page + 1] != bitcast<u32>(chunk.y) {
        return false;
    }
    let local = pixel - chunk * CHUNK_PIXELS;
    let quadrant = local / PIECE;
    let packed = occluder_pages[page + 2 + quadrant.y * QUADRANTS + quadrant.x];
    let flags = packed >> 16u;
    if (flags & 1u) == 0u {
        return false;
    }
    // Flat sprite painter order: south (lower world Y) is in front. Use
    // the tile center as its foot, with half a tile of same-cell tolerance.
    let object_foot = pixel.y - local.y % (2 * PIECE) + PIECE;
    if f32(object_foot) > ground_y + f32(PIECE) {
        return false;
    }
    var uv = vec2(local.x % PIECE, PIECE - 1 - local.y % PIECE);
    if (flags & 8u) != 0u { uv.x = PIECE - 1 - uv.x; }
    if (flags & 4u) != 0u { uv.y = PIECE - 1 - uv.y; }
    if (flags & 2u) != 0u { uv = uv.yx; }
    var layer = packed & 65535u;
    if layer >= 512u {
        layer = 256u + (layer >> 9u);
        uv = vec2(local.x % PIECE, PIECE - 1 - local.y % PIECE);
    }
    if layer >= 73u && layer < 97u {
        let sample = plant_pixel(layer, vec2<u32>(uv), projected, light_texel(WIND), light_texel(CONTACT));
        uv = vec2<i32>(sample.xy);
        layer = sample.z;
    }
    uv.y += i32(layer >> 8u) * PIECE;
    let receiver = round(textureLoad(terrain_relief, uv, i32(layer & 255u), 0).a * 255.0);
    return receiver > 0.0 && height < receiver;
}
