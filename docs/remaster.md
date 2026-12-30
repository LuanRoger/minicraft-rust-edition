# Lighting a pixel-art world

[Paired screenshots, experiments and measurements](benchmark/remaster/README.md)

The visual target was the [sunny cove](reference.png): a warm patch of grass,
blue-green shade, readable water depth and short, distinct cast shadows. The
experiment keeps the existing atlas, skin, 16-pixel tiles, world generator,
collision and camera rules. Lighting changes how a surface reads. It never
changes which tile or sprite occupies a world position.

## One sky, several surfaces

`Sky::evaluate` in [`lighting.rs`](../src/lighting.rs) computes solar and lunar
directions, radiance, sky fill and grading from the same clock. The default
azimuth and tilt are both 52°. At noon the sun is above and to the left, so
the projection reaches beyond a tree's trunk. Replacing the old white-noon
calibration with warm direct light and cooler ambient light gives the same
green swatch different colors in sun and shade. Low sun shifts toward orange;
moonlight, exposure and saturation change continuously across twilight.

The [cloud shader](../src/shaders/lighting/clouds.wesl) projects the receiver
onto a moving plane. Three octaves of periodic value noise (weights 65/26/9%)
break up its edges. The coverage curve compensates for values clustering near
the mean, preserving completely clear and opaque endpoints. Default feature
size is 144 logical pixels. Weather drives coverage and optical thickness.
An overcast sky returns some lost daylight as diffuse fill, keeping the
ground legible as direct shadows fade. Wind, rain timing, moisture and drying
still use the existing simulation.

The [shared shader](../src/shaders/lighting.wesl) treats sunlight, moonlight,
ambient occlusion, local irradiance, indirect light and emission separately.
Grass tips pick up yellow light, sand warms less, crowns get a narrow rim,
and rock faces pick up less sky than horizontal stone. Dark outlines limit
the rim. Stairs, ruins and chests keep the neutral material. Raised receivers
use their own cloud height and reduce self-shadowing from the ground field.
The [soil shader](../src/shaders/lighting/soil.wesl) varies grass and sand
at two scales and darkens wet surfaces. Wet stone and shallow pools catch
sky light. The variation follows the F6 control.

Water retains the existing floor, depth, waves, reflection modes and foam
mask. The [surface shader](../src/shaders/water/surface.wesl) gives shoals
more turquoise light and deep water stronger absorption. A sparse glint
has a fixed pixel center and a smoothly varying intensity. At sunset,
sun-facing wave crests reflect long gold streaks. Rain weakens reflections;
the brighter foreground drops use the existing particle draw and capacity.
The HDR canvas still uses linear tonemapping and thresholded bloom. No
additional full-screen pass or history buffer is needed.

## Corners and coordinates

Each logical tile already contains four atlas quadrants. The chunk worker
computes each [corner](../src/rendering/transitions.rs) from its four incident
elevations, including the generator halo. It averages the two horizontal and
two vertical differences, packs the slopes into the quadrant's existing RG
bytes and reuses those samples for mist. Only two rows of corners are needed
at a time. The elevation inspector keeps its grayscale encoding.

The [terrain shader](../src/shaders/terrain.wesl) interpolates the four
slopes at the world pixel center. Atlas color, alpha, orientation and sprite
relief still use integer texel loads. A bevel on a cliff can now follow the
hill underneath it. Adjacent chunks compute the same edge samples regardless
of arrival order. The packed image remains 128 × 128 × 8 bytes.

Ground variation adds the floating origin modulo 32 × 4096 pixels before
sampling. Cloud phase wraps on the noise lattice. The water flash pattern
repeats every 64 tiles, exactly one 1024-pixel chunk, so a rebase preserves
its phase even at negative coordinates. That repetition is a tradeoff on
very wide views.

## Player and shadow ownership

[`player.rs`](../src/player.rs) creates one mesh and material after the
lighting texture exists. Movement still chooses the original sheet frame
and mirror flag. A `MeshTag` passes those bits to the
[fragment shader](../src/shaders/player.wesl) without editing or uploading
the sheet as the player walks. Per-pixel height and a rounded normal let the
same sky and local lights illuminate the body. `LightingTargets` updates
the terrain, water and player bindings together on shadow or GI target changes.

The [shadow pass](../src/rendering/reflection/shadows/gpu.rs) appends one
reserved instance to the static scene buffer. Its position and mask index
come from a uniform, so walking leaves chunk instances cached. The caster
uses the visible land frame and mirror flag with one foot pivot. It
disappears while hidden or swimming. Exposed cliff edges project a connected
shadow with softened outer corners. The whole field still takes one draw.

The night light is a `LocalLight` on the player, with a 65-pixel radius,
height 21 and no visible emitter sprite. Its strength follows solar elevation
and visibility. It shares the existing light limit and occlusion queries,
including when swimming. It changes no inventory, movement or combat state.
This is an artistic readability choice. The projection remains a 2D
approximation: the ground shadow field cannot represent every overlap of
raised objects. See [player motion](benchmark/motion/README.md) for the
pose sequence, swing projection and surface-specific footsteps.
