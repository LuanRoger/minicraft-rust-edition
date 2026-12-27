#!/usr/bin/env bash
# Run from the repository root, on a fixed-size display at 100% UI scale.
set -euo pipefail
mode=${1:-all}
case "$mode" in
    color|sun|storm|pan|lights|all|bench) ;;
    *) echo "usage: $0 [all|color|sun|storm|pan|lights|bench [site ...]]" >&2; exit 2 ;;
esac
out=target/e0
mkdir -p "$out"
cargo build --locked --release --features debug-tools -j "${CARGO_BUILD_JOBS:-2}"
cp target/release/minicraft-rust-edition "$out/environment.tmp"
mv "$out/environment.tmp" "$out/environment"

if [[ $mode == bench ]]; then
    shift
    if [[ $# == 0 ]]; then set -- shore storm; fi
    logs="$out/$(date -u +%Y%m%d-%H%M%S)"
    mkdir "$logs"
    echo "Benchmark logs: $logs"
    for pass in 1 2 3; do
        for site in "$@"; do
            [[ $site =~ ^[a-z-]+$ ]] || exit 2
            log="$logs/$site-$pass.log"
            timeout -k 5 180 "$out/environment" --particle-baseline "$site" >"$log" 2>&1 || {
                tail "$log" >&2
                exit 1
            }
            if grep -E 'ERROR|panicked' "$log"; then exit 1; fi
            grep '^BASELINE ' "$log"
            grep -E 'reflection=|weather_tick=|frame_p99_ms|^GPU render/environment_frame/elapsed_gpu |GPU frame unavailable' "$log" || true
            if [[ $site == storm* ]]; then grep -q 'weather_tick=5400 ' "$log"; fi
        done
    done
    exit 0
fi

capture() {
    local base=$out/$1-$2
    rm -f "$base"{,-53}-{logical,window}.png
    timeout -k 5 180 "$out/environment" --e0 "$@" >"$base.log" 2>&1 || {
        tail "$base.log" >&2
        exit 1
    }
    if grep -E 'ERROR|panicked' "$base.log"; then exit 1; fi
    test -s "$base-logical.png"
    test -s "$base-window.png"
    echo "$1 $2"
}
states() {
    local site=$1 variant
    shift
    for variant in "$@"; do capture "$site" "$variant"; done
}

equal() {
    magick compare -metric AE "$out/$1-logical.png" "$out/$2-logical.png" null:
}
different() {
    local delta
    delta=$(magick "$out/$1-logical.png" "$out/$2-logical.png" -compose difference -composite \
        -format '%[fx:maxima>0]' info:)
    [[ $delta == 1 ]] || { echo "No visible change: $1 $2" >&2; exit 1; }
}

# The cactus is centered on the seed-42 shore camera. Measure the two
# flanks inside its silhouette and the ground just under its foot.
if [[ $mode == all || $mode == sun ]]; then
    for direction in east north west south; do
        states shore "sun-$direction" "sun-$direction-no-contact"
    done
    states shore sun-east-flat sun-west-flat sun-east-low sun-east-low-no-contact
    read -r w h < <(magick identify -format '%w %h\n' "$out/shore-sun-east-logical.png")
    mean() {
        magick "$out/shore-sun-$1-logical.png" -crop "$2+$((w/2+$3))+$((h/2+$4))" \
            +repage -grayscale Rec709Luminance -format '%[fx:mean]' info:
    }
    for light in east west east-flat west-flat; do
        left=$(mean "$light" 3x9 -4 -4)
        right=$(mean "$light" 3x9 1 -4)
        echo "$light: left $left right $right"
        case $light in
            east) awk -v l="$left" -v r="$right" 'BEGIN {exit !(r > l + 0.04 && l > 0.02)}' ;;
            west) awk -v l="$left" -v r="$right" 'BEGIN {exit !(l > r + 0.04 && r > 0.02)}' ;;
            east-flat) flat="$left $right" ;;
            west-flat) [[ "$flat" == "$left $right" ]] ;;
        esac
    done
    for light in east west north south east-low; do
        on=$(mean "$light" 6x2 -3 8)
        off=$(mean "$light-no-contact" 6x2 -3 8)
        echo "$light: contact $on off $off"
        awk -v on="$on" -v off="$off" 'BEGIN {exit !(on < off)}'
    done
fi
if [[ $mode == all || $mode == color ]]; then
    states shore strip dawn noon dusk midnight overcast night-dark night-no-bloom bands no-normals \
        no-ambient no-direct no-grade reinhard luma display full no-bloom split \
        identity luminance threshold night-threshold clipping shafts clear-air slices \
        morning morning-no-contact noon-no-contact evening-no-contact \
        swatch-noon swatch-dusk swatch-night
    grep -E 'E4 RGBA16Float red channel \(binary16\): \[31c[23], 3800, 3c00, 4000, 4400, 4800\]' "$out/shore-strip.log"
    equal shore-no-grade shore-identity
    different shore-dawn shore-clear-air
    different shore-dawn shore-shafts
    # Removing the sources should darken their surroundings, well beyond the cores.
    magick "$out"/shore-{midnight,night-dark}-logical.png -compose minus_src -composite \
        -colorspace gray -threshold 5% -format '%[fx:mean*w*h]\n' info: |
        awk '{print "Night pixels lit by local sources:", $1; exit !($1 > 1000)}'
    different shore-midnight shore-night-no-bloom
    different shore-morning shore-morning-no-contact
    different shore-noon shore-noon-no-contact
    different shore-dusk shore-evening-no-contact
    for view in threshold clipping; do
        [[ $(magick "$out/shore-$view-logical.png" -format '%[fx:maxima]' info:) == 0 ]]
    done
    different shore-threshold shore-night-threshold
    for state in noon dusk night; do
        magick "$out/shore-swatch-$state-window.png" -crop 84x20+18+18 +repage "$out/swatch-$state.png"
    done
    [[ $(magick "$out/swatch-noon.png" -format '%k' info:) == 3 ]]
    for state in dusk night; do
        magick compare -metric AE "$out/swatch-noon.png" "$out/swatch-$state.png" null:
    done
    states canopy dawn dusk bands no-normals
    states night full no-bloom no-light move-light
fi
if [[ $mode == all || $mode == lights ]]; then
    states shore lantern lantern-moved lantern-dark lantern-coreless lantern-bloom \
        lantern-direct lantern-direct-coreless lantern-emission lantern-open lantern-emitted lantern-bounce \
        lantern-source lantern-occupancy lantern-reflectance lantern-secondary lantern-indirect
    for effect in dark coreless open moved bloom; do different shore-lantern "shore-lantern-$effect"; done
    equal shore-lantern-direct shore-lantern-direct-coreless
    different shore-lantern shore-lantern-bounce
fi
if [[ $mode == all || $mode == pan ]]; then
    for site in negative positive far-west far-east; do
        for view in pan dawn-pan; do
            capture "$site" "$view"
            base="$out/$site-$view"
            read -r w h < <(magick identify -format '%w %h\n' "$base-logical.png")
            crop="$((w-69))x$((h-16))"
            magick "$base-logical.png" -crop "$crop+61+8" +repage "$out/left.png"
            magick "$base-53-logical.png" -crop "$crop+8+8" +repage "$out/right.png"
            magick compare -metric AE "$out/left.png" "$out/right.png" null:
        done
    done
fi
if [[ $mode == all || $mode == storm ]]; then
    states storm 10 45 75 85 90 10-hidden 45-hidden 75-hidden 45-no-impacts \
        45-wet 45-wet-low 45-wet-reload 45-wet-off 45-pools 45-ids 45-ripples \
        45-dawn 45-dawn-shafts 45-dawn-slices 45-dawn-mist 45-west-pan 45-pan \
        45-30fps 45-60fps 45-120fps 10-dusk 45-dusk 75-dusk 90-dusk
    states grove 45 45-calm 45-still
    grep 'Storm tick 5400 ' "$out/storm-90.log"
    equal storm-45-wet storm-45-wet-low
    equal storm-45-wet storm-45-wet-reload
    equal storm-45-wet storm-45-wet-off
    equal storm-45-30fps storm-45-60fps
    equal storm-45-60fps storm-45-120fps
    different storm-45 storm-45-hidden
    different storm-45 storm-45-no-impacts
    different grove-45 grove-45-calm
    different grove-45-calm grove-45-still
fi
