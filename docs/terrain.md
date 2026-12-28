# Surface generation

The surface keeps continuous elevation and semantic terrain. On top of that,
the existing vegetation field concentrates trees in groves separated by open
ground. Grass and sand still control plant placement.

Stairs and abandoned villages use separate seeded grids of candidates in world
coordinates. Stairs prefer the edge of rock, with higher grass as a fallback.
Villages place two to four ruined houses on grass, with at least one chest and
clear doorways. The generators leave their surroundings traversable and keep
the village footprint clear of stairs. Stairs and chests currently mark surface
features; underground levels and chest interactions are future gameplay work.

Each chunk checks only the candidate regions that can affect its stored cells
and one-tile halo. Terrain validation uses the chunk's existing samples where
possible and evaluates the same global field outside the halo. Landmarks
replace vegetation where they stand and share its one-byte feature slot. No
global layout cache, per-tile entities, or extra allocations per chunk are
needed for landmark placement.

The village layouts and candidate search are independent of Minicraft+; its
surface generation is a reference for the landmarks and how they fit the
terrain. The renderer uses the existing Minicraft+ texture assets already
included with the remake.
