# Player settings

Player settings live in `settings.ron` beside the executable, independent of
`saves/world.ron`. Version `1` files containing only Master and Music remain
valid; missing fields use defaults. Changes use a validated, synced temporary
file and atomic replacement. A failed write leaves the active preference and
the existing file intact. Invalid or unsupported files are not overwritten by
ordinary edits. Explicit Restore Defaults first copies such a file to a new
`settings.ron.invalid-N` backup; files larger than 16 KiB require manual
recovery.

Settings are available from the title and pause menus. Display mode and
windowed resolution changes require confirmation within 15 seconds or revert.
VSync uses the platform's supported present mode; the optional frame limit
does not change simulation rules. HUD scale uses whole physical pixels and is
clamped when the screen is too small. Controls expose stick deadzones and
controller glyph families; bindings remain fixed.

## Graphics presets

| Setting | Low | Medium | High |
| --- | --- | --- | --- |
| Reflection | Environment | Environment | Hardware ray query |
| Refraction / caustics | Off / Off | On / Off | On / On |
| Waves | Simplified | Full | Full |
| GI | Direct | Direct | One Bounce |
| Cloud / object shadows | Off / Contact | On / Projected | On / Projected |
| Normal maps / local occlusion | Off / Off | On / On | On / On |
| Mist / light scattering | Off / Off | On / Off | On / On |
| Bloom | Off | On | On |
| Color grading | On | On | On |
| Particle slots / density | 8192 / 25% | 32768 / 60% | 65536 / 100% |

High is the default. Simplified waves disable foam and coastal crests; contact
shadows retain the existing shadow pass but disable directional projection.
Changing a quality value selects Custom unless the complete configuration
matches a preset. Hardware reflections fall back to Environment and One Bounce
to Direct if unsupported; the saved request is not replaced. Particle capacity
falls back to a supported smaller level or disables GPU particles when none is
available. Particle density affects visual emission only, not rain or farming.

Graphics preferences update the existing rendering resources without storing
debug structures. The debug panels show or manipulate the active runtime
values; their changes are session-only. Mist, cloud-shadow and scattering
preferences affect the rendered weather copy, not saved weather simulation.

On entry, the existing terrain preloader keeps the title preview until chunks
are prepared. After committing the new world, the loading screen remains while
the render world confirms the chunk meshes, materials, water and lighting
targets, and pipeline readiness across completed render schedules. Cancel
returns to title if initialization cannot finish. The dedicated `menu.mp3`
uses the existing mixer and music scheduler.
