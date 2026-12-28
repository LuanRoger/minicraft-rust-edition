use bevy::{
    asset::RenderAssetUsages,
    prelude::Image,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use image::{Rgba, RgbaImage, imageops};

pub(super) const FRAME: u32 = 16;

pub(crate) fn skins() -> RgbaImage {
    image::load_from_memory(include_bytes!(
        "../../resources/resources/textures/skins.png"
    ))
    .expect("bundled Minicraft+ skins PNG")
    .into_rgba8()
}

pub(super) fn sheet() -> Image {
    let skins = skins();
    let hud = image::load_from_memory(include_bytes!(
        "../../resources/assets/textures/gui/hud.png"
    ))
    .expect("bundled Minicraft+ HUD PNG")
    .into_rgba8();

    // Paul occupies the first four frames: south, north, east idle, east step.
    let mut paul = imageops::crop_imm(&skins, 0, 0, 4 * FRAME, FRAME).to_image();
    for pixel in paul.pixels_mut() {
        // Minicraft+ replaces pure white with the player's default shirt color.
        if pixel.0 == [255; 4] {
            *pixel = Rgba([51, 51, 0, 255]);
        }
    }

    let mut atlas = RgbaImage::new(4 * FRAME, 3 * FRAME);
    imageops::replace(&mut atlas, &paul, 0, 0);
    let upper_body = imageops::crop_imm(&paul, 0, 0, 4 * FRAME, FRAME / 2).to_image();
    // Reuse the two original HUD wake frames behind the cropped upper body.
    for phase in 0..2 {
        let wake = imageops::crop_imm(&hud, 40, phase * 8, 8, 8).to_image();
        let mirrored = imageops::flip_horizontal(&wake);
        let row = i64::from((phase + 1) * FRAME);
        for column in 0..4 {
            let x = i64::from(column * FRAME);
            imageops::replace(&mut atlas, &wake, x, row + 3);
            imageops::replace(&mut atlas, &mirrored, x + 8, row + 3);
        }
        imageops::overlay(&mut atlas, &upper_body, 0, row);
    }

    Image::new(
        Extent3d {
            width: atlas.width(),
            height: atlas.height(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        atlas.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
