#!/usr/bin/env bash
# Run from the project root. Keep window geometry unchanged across launches.
set -euo pipefail
cargo build --locked --features debug-tools
out=target/e0
mkdir -p "$out"
cp target/debug/minicraft-rust-edition "$out/capture"
capture() {
    timeout 60 "$out/capture" --particle-rain=1 --e0 "$1" "$2" > "$out/$1-$2.log" 2>&1
    grep -q 'E0 device features' "$out/$1-$2.log"
    test -s "$out/$1-$2-logical.png"
    test -s "$out/$1-$2-window.png"
}
for site in negative positive far-west far-east; do
    for variant in pan full; do
        capture "$site" "$variant"
        base="$out/$site-$variant"
        read -r w h < <(magick identify -format '%w %h\n' "$base-logical.png")
        # Move right 53 pixels; omit eight pixels of filter support on every side.
        crop="$((w-69))x$((h-16))"
        magick "$base-logical.png" -crop "$crop+61+8" +repage "$out/before.png"
        magick "$base-53-logical.png" -crop "$crop+8+8" +repage "$out/after.png"
        echo "$site $variant $crop"
        differences=$(magick "$out/before.png" "$out/after.png" -compose difference \
            -composite -channel RGB -separate +channel -evaluate-sequence max \
            -threshold 0 -format '%[fx:round(mean*w*h)]' info:)
        echo "$differences differing pixels"
        [[ $differences == 0 || $variant == full ]]
    done
done
capture canopy full
for variant in full no-light move-light no-bloom; do capture night "$variant"; done
for variant in full no-clouds no-shadows no-contact shadow-mask contact-mask no-reflection \
    no-bloom no-rain no-particles no-normals no-slopes no-direct no-ambient \
    no-refraction no-waves no-foam no-highlights no-caustics; do
    capture shore "$variant"
done
magick "$out/shore-"{full,hide-rain}"-logical.png" -compose difference -composite \
    -colorspace gray -threshold 0 "$out/rain-coverage.png"
cp "$out/shore-full-logical.png" "$out/replay.png"
capture shore full
magick compare -metric AE "$out/replay.png" "$out/shore-full-logical.png" null:
