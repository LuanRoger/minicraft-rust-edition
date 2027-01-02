# Player settings

Player settings are stored in `settings.ron` beside the executable, separately
from `saves/world.ron`. The current version is `1`; it contains `master` and
`music` volumes between `0.0` and `1.0`. Missing files use defaults.

The Settings screen on the title and pause menus adjusts these values and offers Restore
Defaults. Changes are written through a synced temporary file and replace the
settings file only after validation. Invalid or unsupported files are left
untouched and reported in the menu; move or repair the file before saving new
settings. World creation and loading do not change preferences.

The F10 audio debugger edits runtime mixer values only. Its changes do not
write `settings.ron`. Later settings can extend the versioned preferences format
without serializing the live rendering or audio resources.
