# Performance

The engine draws on the GPU in large batches, so most scenes need no tuning. These rules matter once a world gets big.

- Measure first: `inspect {performance: true}` runs the scene for a moment and reports the time per frame on processor and graphics card, what costs most (scripts, physics, passes, lights, triangles by model), and what to change.
- Shaders are prepared before play, not during it: before a scene starts, the loading screen builds every model, material, effect, filter and sound that the game's files name in quotes. Names put together in code (`"tree" .. i`) are not found; write the full names once in a list, such as `local kinds = { "tree1", "tree2" }`.
- What stands behind other things is not drawn; nothing has to be set up for that.
- Entities with the same model and material are drawn together. Vary with `params`, colours per instance (`e:set` makes a separate material) only where it shows.
- Use terrain `scatter` for anything placed by the thousand. It streams, and only loads the detail each distance needs.
- LODs are automatic. Check them with `inspect` asset `models/x`: `lods` are triangle counts, `lodDistances` where each starts. Lower `lodScale` for clutter, raise it for heroes. Give small props a `cull` distance.
- Triangle budgets at full detail: props 500-5,000, characters 10,000-40,000, hero pieces more. SDF meshes: raise `voxel` before anything else.
- Shadows cost most. Keep `shadows = true` on lamps to the few that matter, and `shadowDistance` no larger than needed.
- Large smoke sprites covering the screen are expensive; prefer fewer, denser ones.
- In scripts, avoid `world.all()` and `world.near()` for every entity every frame; use a timer (`world.every(0.2, ...)`) for decisions and `update` for motion.
- Texture size 1024 is right for most surfaces; 2048 for terrain cliffs and hero props.

- Live light runs on spare processor cores and costs the graphics card little. On wide open land `giCell = 2` reaches further for the same price; `gi = false` saves it. `world.post("clouds")` costs about as much as all other sky and fog together.

Settings that trade quality for speed: `env = { aa = "fxaa", shadowSize = 1024, cascades = 2, ao = 0, contactShadows = false, bloom = 0 }`.
