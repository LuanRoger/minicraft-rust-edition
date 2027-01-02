# Wooden tools and terrain edits

Wooden tools use the Minicraft+ workbench requirement, five wood, and wood
discovery. The existing stone and iron recipes and ore gates remain unchanged.
The wooden pickaxe therefore mines stone but not iron, unlike Minicraft+.
Wooden axes and pickaxes reduce stamina cost rather than the number of hits
needed for ordinary resources. The shovel uses the existing farming-tool
stamina scale.

Wooden sword damage is 3 with 24 uses. Wooden axe, pickaxe, shovel and hoe
have 18 uses each and deal 2 melee damage. Axe and pickaxe spend 8 stamina per ordinary harvest
strike, versus 12 for bare hands; the shovel and hoe spend 6 per successful
soil action. Stone tools keep their existing durability and damage. A wooden
pickaxe cannot harvest iron ore.

Shovel edits are sparse terrain replacements in the existing chunk edit store.
Resource clearing is applied first, then terrain, construction and cultivation.
Edits update chunk margins and invalidate pending chunk jobs. Surface grass
spreads to adjacent empty dirt through bounded sampling of resident chunks
while world time advances. Existing saves without terrain edits load with an
empty replacement list.
