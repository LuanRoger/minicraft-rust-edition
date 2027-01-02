# Application lifecycle

Production starts in `Title`, with a deterministic seed 42 Surface preview.
The existing world renderer, chunk streamer, lighting, water and particles draw
the preview. Its clock and weather are held at a stable daytime condition while
wind and environmental animation continue. Gameplay input, player rendering,
HUD and survival simulation are disabled.

Continue loads the single primary save or its recoverable backup on the I/O
task pool. New World validates its random or entered seed and, when a save
exists, asks for confirmation before archiving both files. The originals remain
in place until an explicit save. Errors return to the title without replacing
the originals.

`Loading` retains the preview while preparing the initial 5-by-5 chunk region
with at most four preparation tasks; the preview streamer can also have up to
four pending tasks. Its count represents prepared chunks, not
elapsed time. A changed preview revision discards and restarts preparation.
Once ready, the old stream and its pending work are discarded, the prepared
chunks are installed in the existing renderer, and `Gameplay` fades in. Pausing
enters `Pause`; Save and Exit returns to `Title` only after the save succeeds.

Title and gameplay share the music channel. Title requests the supplied
`surface-home.mp3`; entering a world hands control back to the gameplay music
scheduler. The F10 debugger continues to edit runtime audio independently of
the player preferences described in [settings.md](settings.md).

## Text resources

English help is embedded from `resources/texts/en/help/`; credits are embedded
from `resources/texts/en/credits.md`. The bitmap layout supports headings,
paragraphs, lists, basic emphasis and line breaks. It wraps and paginates at
the current device's glyph widths. Unsupported characters and unknown action
tags become `?`. Tags such as `[Use]`, `[Craft]`, `[Bag]`, `[Move]` and `[Aim]`
resolve through the same bindings as gameplay, with keyboard labels or the
active Xbox/PlayStation atlas glyphs. This structure does not add localization.

The title source is 1440×288 and is reduced by an integer factor of six. The
bitmap font uses 8×8 glyphs in a 256×256 atlas. The loading bar uses the
88×8 strips at y=32 and y=40 in the 88×56 HUD atlas; no new bar art is used.

## Developer captures

`MINICRAFT_CAPTURE` with an existing gameplay replay selects the explicit
debug-only gameplay initialization path. The `menu*` replays exercise the
production title path using isolated saves. See
[the menu verification record](benchmark/menu/README.md).
