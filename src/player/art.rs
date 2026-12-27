use bevy::{
    asset::RenderAssetUsages,
    prelude::Image,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const POSES: [[&str; 16]; 3] = [
    [
        "....####....",
        "..##aaaa##..",
        ".#aahhaaaa#.",
        ".#aaaagggg#.",
        "#aag######g#",
        "#ag#bbbss#g#",
        "#ag#s#ss#sg#",
        ".#g#s#ss#s#.",
        "..#gssssg#..",
        "..#oooooo#..",
        ".#aggyygaa#.",
        ".#agaaaaag#.",
        ".#s#gggg#s#.",
        "..##bbbb##..",
        "...#bb#bb#..",
        "...###.###..",
    ],
    [
        "....####....",
        "..##aaaa##..",
        ".#aahhaaaa#.",
        ".#aaaagggg#.",
        "#aaag######.",
        "#aaggbbsss#.",
        "#aaggbs#ss#.",
        ".#agggs#ss#.",
        "..#gggsss#..",
        ".##oooooo#..",
        "#bb#aaaag#..",
        "#yb#gaa#g#..",
        "#bb#gss#g#..",
        ".##gb##bb#..",
        "....#bbb#...",
        "....#####...",
    ],
    [
        "....####....",
        "..##aaaa##..",
        ".#aahhaaaa#.",
        ".#aaaaaaag#.",
        "#aaaaaaaaag#",
        "#gaaaaaaaag#",
        "#ggaaaaaagg#",
        ".#gggaaggg#.",
        "..#gggggg#..",
        "..#oooooo#..",
        ".#a######a#.",
        ".#a#yyyy#a#.",
        ".#s#byyb#s#.",
        "..##bbbb##..",
        "..#bb#bb#...",
        "..###.###...",
    ],
];

pub(super) fn sheet() -> Image {
    let mut pixels = vec![0; 80 * 60 * 4];
    for (row, pose) in POSES.iter().enumerate() {
        for frame in 0..5 {
            let mut dot = |x: usize, y: usize, color: [u8; 4]| {
                let i = ((row * 20 + y) * 80 + frame * 16 + x) * 4;
                pixels[i..i + 4].copy_from_slice(&color);
            };
            let swimming = frame >= 3;
            if !swimming {
                for x in 2..14 {
                    dot(x, 17, [12, 18, 29, 105]);
                    if (4..12).contains(&x) {
                        dot(x, 18, [12, 18, 29, 80]);
                    }
                }
            }
            let step = matches!(frame, 1 | 2);
            for (y, line) in pose.iter().enumerate().take(if swimming { 10 } else { 16 }) {
                for (x, ink) in line.bytes().enumerate() {
                    let rgb = match ink {
                        b'.' => continue,
                        b'#' => [30, 26, 44],
                        b'a' => [48, 161, 154],
                        b'h' => [119, 221, 188],
                        b'g' => [31, 82, 97],
                        b'b' => [97, 55, 52],
                        b's' => [255, 202, 143],
                        b'o' => [239, 80, 44],
                        b'y' => [255, 178, 62],
                        _ => unreachable!(),
                    };
                    let lift = step && (y < 14 || (x < 6) == (frame == 1));
                    let top = if swimming { frame + 3 } else { 2 };
                    dot(
                        x + 2,
                        y + top - usize::from(lift),
                        [rgb[0], rgb[1], rgb[2], 255],
                    );
                }
            }
            if swimming {
                for x in 1..15 {
                    if (x + frame) % 5 != 0 {
                        dot(x, 16 + usize::from(x > 3 && x < 12), [177, 237, 246, 210]);
                    }
                }
            }
        }
    }
    Image::new(
        Extent3d {
            width: 80,
            height: 60,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
