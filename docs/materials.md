# Materials

`materials/x.luau` returns a table. Use it with `geo:mat("x")` or `material = "x"` on an entity. The name of a texture works there too, for a plain surface covered with it. For a plain colour write it directly: `"#8a8d90 metal=1 rough=0.3"` (also `glow`, `alpha`, `clearcoat`, `transmission`).

| Key | Meaning (default) |
|---|---|
| `color`, `alpha`, `rough` (0.7), `metal` (0) | base look; with a texture they multiply it |
| `texture`, `size` | texture name or inline definition; metres per repeat (1) |
| `triplanar`, `untile`, `parallax` | project from three sides without UVs; 0..1 hides repetition; relief depth in metres |
| `space` | `"world"`: patterns lie in the world, so walls side by side line up (default). `"object"`: they go where the object goes; use it for everything that moves or turns |
| `normal`, `ao` | strengths (1) |
| `emissive`, `glow` | light given off; 1 is white on screen, 3+ blooms |
| `blend` | `opaque clip alpha add multiply premultiplied` |
| `side` | `front back double` |
| `wind` | sway, for plants and cloth |
| `clearcoat`, `clearcoatRough`, `reflectance`, `transmission`, `thickness`, `ior`, `absorb`, `absorbDistance`, `subsurface`, `anisotropy` | car paint, glass, skin, brushed metal |
| `unlit`, `fog`, `depthBias` | special cases |
| `uniforms`, `textures`, `vertex`, `surface`, `light`, `functions` | your own shader code |

## Shader code
Code is WGSL statements placed inside the engine's shader, so lighting, shadows and fog still apply. Uniforms are available by name; `textures = { mask = "rust", bump = "rust:normal" }` adds samplers called `mask(uv)`.

`surface` edits `s`: `albedo alpha normal rough metal emissive ao height reflectance clearcoat transmission subsurface unlit through`. It reads `c`: `pos nrm wpos wnormal uv color view dist ao edge front tag` and `time`.
`c.pos` is the place in the pattern in metres, following `space`: use it for noise, veins, grids and wear. `c.wpos` is always the place in the world: use it for distances to a point, height fog, a wave through the level.
`vertex` moves `p` (world position) and `n`; it reads `lp` (local position), `origin`, `uv`, `color`, `time`.
`light` edits the final `color: vec4<f32>` after lighting, for toon bands, rims or holograms; it reads `s` and `c`.
`behind(c)` is the distance to whatever is seen through this surface: water depth, soft shields.
`scene(c, offset, blur)` is the picture behind this surface, bent by `offset` (in screen heights) and blurred by 0..1: heat haze, cloaks, frosted glass, refraction. Its colours are final: either set `s.unlit = true` and `fog = false`, or keep the lighting and put it in `s.through`, which is added as it is (water, wet glass).
Your uniforms may be named like the engine's inputs; yours win.
WGSL needs `let` for constants, `var` for variables, and floats with a decimal point.

```lua file=materials/worn_doc.luau
return {
	uniforms = { paint = "#b8412c", wearAt = 0.6 }, rough = 0.4,
	surface = [[
		let n = noise3(c.pos * 9.0) * 0.5 + noise3(c.pos * 31.0) * 0.25;
		let worn = smoothstep(wearAt, wearAt + 0.08, c.edge + n * 0.14);
		s.albedo = mix(paint, vec3<f32>(0.55, 0.54, 0.52), worn);
		s.metal = worn;
		s.rough = mix(0.45, 0.3, worn) + (1.0 - c.ao) * 0.4;
	]],
}
```
```lua file=materials/holo_doc.luau
return {
	blend = "add", unlit = true, side = "double", uniforms = { tint = "#48e0ff" },
	vertex = [[ p += n * sin(p.y * 30.0 + time * 9.0) * 0.004; ]],
	surface = [[
		let rim = pow(1.0 - abs(dot(c.view, s.normal)), 2.0);
		let lines = 0.6 + 0.4 * sin(c.wpos.y * 160.0 - time * 6.0);
		s.albedo = tint * (rim * 2.0 + 0.15) * lines; s.alpha = 1.0;
	]],
}
```
```lua file=materials/toon_doc.luau
return { color = "#e8a13c", light = [[ let l = luma(color.rgb); color = vec4<f32>(color.rgb * (floor(l * 4.0 + 0.5) / 4.0) / max(l, 0.001), color.a); ]] }
```

## Noise library
In every shader: `noise2 noise3 fbm2(p,oct) fbm3(p,oct)` run from -1 to 1 around 0; **`noise2u noise3u fbm2u fbm3u` are the same from 0 to 1**, which is usually what you want for mixing. `ridged2 cells2(p)` (x distance, y border distance, zw random), `hash11 hash21 hash22 hash33 hash31`, `curl3`, `rot2(a)`, `remap sat luma smin hsv palette srgb(r,g,b)`, shapes `sd_box sd_line fill`, constant `TAU`. Tiling versions for textures: `tnoise tfbm tridged tcells(uv, freq) bricks(uv, cols, rows, mortar) hexes(uv, freq)`.

## Starting from one
`base` takes over another definition and changes some of it. It works in files and in code, and for materials, fx, post, textures, sounds and prefabs.
```lua file=materials/acid_doc.luau
return { base = "lava", uniforms = { hot = "#7dff3a", crust = 0.35 } }
```
```lua run
local pool = world.spawn({ name = "pool", model = geo.cylinder(2, 0.2), material = "acid_doc", set = { size = 0.6 } })
pool:set("crust", 0.5)
world.spawn({ model = geo.box(1, 1, 1), material = { base = "ice", rough = 0.1 }, pos = vec3(3, 0.5, 0) })   -- or written in place
pool.material = "gold"                                             -- swapped later
world.material("haze_doc", { fog = false, surface = [[ s.unlit = true; s.albedo = scene(c, vec2<f32>(noise3(c.wpos * 6.0 + time), 0.0) * 0.02, 0.0); ]] })
```

## Changing at run time
`e:set("paint", "#ffffff")` affects one entity. `world.material("name", {...})` defines one from code. See the `library` page for more than forty ready-made ones, from `glass`, `carpaint` and `scifi_panel` to `forcefield`, `hologram`, `dissolve` and `portal`.
