# Terrain and big worlds

Ground from a WGSL height function, streamed around the camera with smooth LOD, colliders and vegetation. One terrain per scene: `terrain = "name"` in the scene, or `world.terrain("name")`.

| Key | Meaning |
|---|---|
| `size` | width in metres, centred on the origin; 0 is endless |
| `height` | code that sets `h` (metres) from `p` (`vec2`, world x and z). With a `map`, `h` starts as the map's height |
| `map` | `{ height = code, res = 1024, erosion = 0.5, seed }` bakes large forms and erodes them with simulated rain; or `{ image = "files/h.png", min, max }`. Needs a finite `size` |
| `detail`, `cells`, `view`, `collide` | metres per vertex nearby (1), tile resolution (64), draw distance (4000), collision (true) |
| `layers` | up to 4 textures painted bottom to top: `{ texture or color, size, slope={a,b}, above={a,b}, below={a,b}, rule="WGSL 0..1", triplanar, rough, tint }`. Rules read `h slope brk c`. `slope` is 0 flat, 1 vertical |
| `material` | a custom material instead of layers |
| `scatter` | vegetation and rocks, below |
| `uniforms`, `functions` | shared by all of the code |

`scatter` entries: `{ model, params, density (per m²), radius (view distance), scale={min,max}, align (0 upright..1 follow slope), sink, collide, shadows, cell, rule }`. The rule sets `k` (chance 0..1) and may set `size`; it reads `p h slope normal flow r2`.

```lua file=terrains/hills_doc.luau
return {
	size = 1024, view = 1500, uniforms = { sea = 0 },
	map = { res = 256, erosion = 0.4, height = [[ h = ridged2(p * 0.0022, 6) * 90.0 - 12.0; ]] },
	height = [[ h += fbm2(p * 0.05, 4) * 1.2; ]],
	layers = {
		{ texture = "grass_ground", size = 5 },
		{ texture = "sand", size = 5, below = { 1, 3 } },
		{ texture = "rock_cliff", size = 12, slope = { 0.15, 0.32 }, triplanar = true },
	},
	scatter = {
		{ model = "pine", density = 0.006, radius = 400, collide = true, rule = [[ k = step(3.0, h) * smoothstep(0.35, 0.2, slope) * smoothstep(-0.1, 0.3, fbm2(p * 0.01, 3)); ]] },
		{ model = "grass_clump", density = 0.8, radius = 40, align = 0.7, rule = [[ k = step(3.0, h) * smoothstep(0.3, 0.15, slope); ]] },
	},
}
```
```lua run
local g = world.terrain("hills_doc")
local p = g:snap(vec3(20, 0, 30), 1)            -- a point 1 m above the ground
assert(p.y == g:height(20, 30) + 1)
g:flatten(vec3(60, 0, 60), 12, 8)               -- building pad: radius, soft edge
g:road({ vec3(0, 0, 0), vec3(60, 0, 40), vec3(140, 0, 60) }, 6)
g:crater(vec3(-30, 0, 10), 5, 2)
g:clear(vec3(90, 0, 60), 20, 1.5)
local n = g:normal(20, 30)
```
`flatten` and `road` also remove scatter from the flat part. `g:clear(pos, radius, taller)` removes it anywhere; with `taller = 1.5`, trees go and grass stays.

## Sizing a world
Water is a large plane with material `water` at sea level. Set fog so the far edge fades (`fog = 0.0004` at 5 km). Raise `shadowDistance` to 200-400 outdoors. Place landmarks, towns and encounters by hand with `world.spawn` on `g:snap(...)`. Thousands of the same model are cheap. Spawn detailed areas when the player comes near and destroy them when they leave:
```lua run
local area = { at = vec3(300, 0, 0), radius = 150, items = nil }
world.every(0.5, function()
	local near = world.camera.pos:flat():dist(area.at) < area.radius
	if near and not area.items then area.items = { world.spawn({ name = "camp", model = geo.box(2, 2, 2), pos = area.at }) }
	elseif not near and area.items then for _, e in area.items do e:destroy() end area.items = nil end
end)
```
