//! Compare the native canvas captures against the reviewed images.
use image::{GenericImageView, RgbImage};
use std::{path::Path, process::ExitCode};

fn load(dir: &Path, scene: &str) -> RgbImage {
    let file = dir.join(format!("{scene}.png"));
    let image = image::open(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert_eq!(image.dimensions(), (480, 270), "{}", file.display());
    image.into_rgb8()
}

fn compare(scene: &str, expected: &RgbImage, actual: &RgbImage, shift: u32) -> bool {
    let width = expected.width() - shift;
    let mut total = 0u64;
    let mut changed = 0;
    for (x, y, pixel) in expected.view(0, 0, width, expected.height()).pixels() {
        let other = actual.get_pixel(x + shift, y);
        let diff: [u8; 3] = std::array::from_fn(|i| pixel[i].abs_diff(other[i]));
        total += diff.into_iter().map(u64::from).sum::<u64>();
        changed += u32::from(diff.iter().any(|&d| d > 2));
    }
    let mean = total as f64 / f64::from(3 * width * expected.height());
    // GPU particle compaction can change which drops overlap at peak rain.
    let allowance = if scene == "rain" { 256 } else { 0 };
    let ok = changed <= allowance && mean <= 0.05;
    let status = if ok { "ok" } else { "FAIL" };
    println!("{scene:10} {status:4} mean |Δ| {mean:.5}, pixels over 2: {changed}");
    ok
}

fn main() -> ExitCode {
    let dir = std::env::args_os()
        .nth(1)
        .expect("usage: compare_visuals <capture directory>");
    let dir = Path::new(&dir);
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/benchmark/remaster/after");
    let mut ok = true;
    for scene in [
        "start", "shore", "sunset", "night", "overcast", "rain", "recovery", "clearing",
        "mountain", "spawn",
    ] {
        let actual = load(dir, scene);
        ok &= compare(scene, &load(&reference, scene), &actual, 0);
        if scene == "start" {
            // The camera alone moves from x=8 to -1 and back at tick 60.
            ok &= compare("crossing", &actual, &load(dir, "crossing"), 9);
            ok &= compare("return", &actual, &load(dir, "return"), 0);
        }
    }
    ExitCode::from(u8::from(!ok))
}
